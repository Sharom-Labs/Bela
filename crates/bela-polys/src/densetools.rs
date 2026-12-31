//! Advanced tools for dense recursive polynomials in `K[x]` or `K[X]`, from
//! `sympy/polys/densetools.py`.
//!
//! `dmp_alg_inject` and `dmp_lift` wait for the algebraic domains.

#![allow(clippy::only_used_in_recursion)]

use std::collections::HashMap;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::Zero as _;

use crate::densearith::{
    dmp_add, dmp_add_term, dmp_exquo_ground, dmp_mul, dmp_mul_ground, dmp_quo_ground, dmp_rem,
    dmp_sub, dup_add, dup_add_term, dup_div, dup_exquo_ground, dup_lshift, dup_mul, dup_mul_ground,
    dup_quo_ground, dup_rem, dup_sqr, dup_sub,
};
use crate::densebasic::{
    Dmp, dmp_convert, dmp_degree, dmp_ground, dmp_ground_lc, dmp_lc, dmp_strip, dmp_tc, dmp_zero,
    dmp_zero_p, dmp_zeros, dup_convert, dup_degree, dup_from_raw_dict, dup_lc, dup_strip, dup_tc,
    dup_to_raw_dict,
};
use crate::domain::{Coef, Dom, PResult, PolyError};

/// The result of evaluating a level: a ground element once the last
/// variable is gone, else a polynomial.
enum Ev {
    C(Coef),
    P(Dmp),
}

impl Ev {
    fn into_dmp(self) -> Dmp {
        match self {
            Ev::P(p) => p,
            Ev::C(_) => unreachable!("ground element where a polynomial was expected"),
        }
    }
}

/// Collects evaluated children into a list: a `dup` of ground elements, or a
/// `dmp` of polynomials.
fn collect(items: Vec<Ev>) -> Dmp {
    if matches!(items.first(), Some(Ev::C(_))) {
        Dmp::L(
            items
                .into_iter()
                .map(|e| match e {
                    Ev::C(c) => c,
                    Ev::P(_) => unreachable!(),
                })
                .collect(),
        )
    } else {
        Dmp::N(items.into_iter().map(Ev::into_dmp).collect())
    }
}

/// `dmp_strip(list, v)` for a list built by [`collect`].
fn strip_collected(items: Vec<Ev>, v: usize) -> Dmp {
    let leaf = matches!(items.first(), Some(Ev::C(_))) || (items.is_empty() && v == 0);
    let d = collect(items);
    if leaf {
        let Dmp::L(c) = d else { return dmp_zero(0) };
        Dmp::L(dup_strip(c))
    } else {
        dmp_strip(d, v)
    }
}

// -- integration and differentiation --------------------------------------------

/// `m!`-style product `(i+1)(i+2)...(i+m)`, as SymPy's loops build it.
fn rising(i: usize, m: usize) -> BigInt {
    let mut n = BigInt::from(i + 1);
    for j in 1..m {
        n *= i + j + 1;
    }
    n
}

/// `dup_integrate(f, m, K)`: the `m`-th indefinite integral.
pub fn dup_integrate(f: &[Coef], m: usize, k: &Dom) -> PResult<Vec<Coef>> {
    if m == 0 || f.is_empty() {
        return Ok(f.to_vec());
    }
    let mut g = vec![k.zero(); m];
    for (i, c) in f.iter().rev().enumerate() {
        g.insert(0, k.exquo(c, &k.from_int(rising(i, m)))?);
    }
    Ok(g)
}

/// `dmp_integrate(f, m, u, K)` (over a ring the coefficients use floor
/// division, as in SymPy).
pub fn dmp_integrate(f: &Dmp, m: usize, u: usize, k: &Dom) -> PResult<Dmp> {
    if u == 0 {
        return Ok(Dmp::L(dup_integrate(f.leaf(), m, k)?));
    }
    if m == 0 || dmp_zero_p(f, u) {
        return Ok(f.clone());
    }
    let v = u - 1;
    let mut g = dmp_zeros(m, v);
    for (i, c) in f.node().iter().rev().enumerate() {
        g.insert(0, dmp_quo_ground(c, &k.from_int(rising(i, m)), v, k)?);
    }
    Ok(Dmp::N(g))
}

fn rec_integrate_in(g: &Dmp, m: usize, v: usize, i: usize, j: usize, k: &Dom) -> PResult<Dmp> {
    if i == j {
        return dmp_integrate(g, m, v, k);
    }
    let h = g
        .node()
        .iter()
        .map(|c| rec_integrate_in(c, m, v - 1, i + 1, j, k))
        .collect::<PResult<_>>()?;
    Ok(dmp_strip(Dmp::N(h), v))
}

/// `dmp_integrate_in(f, m, j, u, K)`: integrate in `x_j`.
pub fn dmp_integrate_in(f: &Dmp, m: usize, j: usize, u: usize, k: &Dom) -> PResult<Dmp> {
    if j > u {
        return Err(PolyError::Other(format!(
            "0 <= j <= u expected, got u = {u}, j = {j}"
        )));
    }
    rec_integrate_in(f, m, u, 0, j, k)
}

/// The factor `n(n-1)...(n-m+1)` of SymPy's `dup_diff` loops.
fn falling(n: i64, m: usize) -> BigInt {
    let mut kk = BigInt::from(n);
    let mut i = n - 1;
    while i > n - m as i64 {
        kk *= i;
        i -= 1;
    }
    kk
}

/// `dup_diff(f, m, K)`: the `m`-th derivative.
pub fn dup_diff(f: &[Coef], m: usize, k: &Dom) -> Vec<Coef> {
    if m == 0 {
        return f.to_vec();
    }
    let mut n = dup_degree(f);
    if n < m as i64 {
        return vec![];
    }
    let mut deriv = Vec::with_capacity(f.len() - m);
    for coeff in &f[..f.len() - m] {
        deriv.push(k.mul(&k.from_int(falling(n, m)), coeff));
        n -= 1;
    }
    dup_strip(deriv)
}

/// `dmp_diff(f, m, u, K)`.
pub fn dmp_diff(f: &Dmp, m: usize, u: usize, k: &Dom) -> Dmp {
    if u == 0 {
        return Dmp::L(dup_diff(f.leaf(), m, k));
    }
    if m == 0 {
        return f.clone();
    }
    let mut n = dmp_degree(f, u);
    if n < m as i64 {
        return dmp_zero(u);
    }
    let (fv, v) = (f.node(), u - 1);
    let mut deriv = Vec::with_capacity(fv.len() - m);
    for coeff in &fv[..fv.len() - m] {
        deriv.push(dmp_mul_ground(coeff, &k.from_int(falling(n, m)), v, k));
        n -= 1;
    }
    dmp_strip(Dmp::N(deriv), u)
}

fn rec_diff_in(g: &Dmp, m: usize, v: usize, i: usize, j: usize, k: &Dom) -> Dmp {
    if i == j {
        return dmp_diff(g, m, v, k);
    }
    let h = g
        .node()
        .iter()
        .map(|c| rec_diff_in(c, m, v - 1, i + 1, j, k))
        .collect();
    dmp_strip(Dmp::N(h), v)
}

/// `dmp_diff_in(f, m, j, u, K)`: differentiate in `x_j`.
pub fn dmp_diff_in(f: &Dmp, m: usize, j: usize, u: usize, k: &Dom) -> PResult<Dmp> {
    if j > u {
        return Err(PolyError::Other(format!("0 <= j <= {u} expected, got {j}")));
    }
    Ok(rec_diff_in(f, m, u, 0, j, k))
}

// -- evaluation -----------------------------------------------------------------

/// `dup_eval(f, a, K)`: Horner evaluation at `a`.
pub fn dup_eval(f: &[Coef], a: &Coef, k: &Dom) -> Coef {
    if a.is_zero() {
        return dup_tc(f, k);
    }
    let mut result = k.zero();
    for c in f {
        result = k.add(&k.mul(&result, a), c);
    }
    result
}

/// `dmp_eval(f, a, u, K)` for `u > 0`: evaluate `x_0` at `a`.
pub fn dmp_eval(f: &Dmp, a: &Coef, u: usize, k: &Dom) -> Dmp {
    if a.is_zero() {
        return dmp_tc(f, u);
    }
    let (fv, v) = (f.node(), u - 1);
    let mut result = dmp_lc(f, u);
    for coeff in &fv[1..] {
        result = dmp_mul_ground(&result, a, v, k);
        result = dmp_add(&result, coeff, v, k);
    }
    result
}

fn eval_ev(g: &Dmp, a: &Coef, v: usize, k: &Dom) -> Ev {
    if v == 0 {
        Ev::C(dup_eval(g.leaf(), a, k))
    } else {
        Ev::P(dmp_eval(g, a, v, k))
    }
}

fn rec_eval_in(g: &Dmp, a: &Coef, v: usize, i: usize, j: usize, k: &Dom) -> Ev {
    if i == j {
        return eval_ev(g, a, v, k);
    }
    let h = g
        .node()
        .iter()
        .map(|c| rec_eval_in(c, a, v - 1, i + 1, j, k))
        .collect();
    Ev::P(strip_collected(h, v - 1))
}

/// `dmp_eval_in(f, a, j, u, K)` for `u > 0`: evaluate `x_j` at `a`.
pub fn dmp_eval_in(f: &Dmp, a: &Coef, j: usize, u: usize, k: &Dom) -> PResult<Dmp> {
    if j > u {
        return Err(PolyError::Other(format!("0 <= j <= {u} expected, got {j}")));
    }
    Ok(rec_eval_in(f, a, u, 0, j, k).into_dmp())
}

fn rec_eval_tail(g: &Dmp, i: usize, a: &[Coef], u: usize, k: &Dom) -> Ev {
    if i == u {
        return Ev::C(dup_eval(g.leaf(), a.last().unwrap(), k));
    }
    let h: Vec<Ev> = g
        .node()
        .iter()
        .map(|c| rec_eval_tail(c, i + 1, a, u, k))
        .collect();
    // SymPy returns the unstripped list here.
    let h = collect(h);
    if i + a.len() < u + 1 {
        Ev::P(h)
    } else {
        Ev::C(dup_eval(h.leaf(), &a[a.len() + i - u - 1], k))
    }
}

/// `dmp_eval_tail(f, A, u, K)` for `len(A) <= u`: evaluate the last
/// `len(A)` variables. Like SymPy, inner levels can keep leading zeros.
pub fn dmp_eval_tail(f: &Dmp, a: &[Coef], u: usize, k: &Dom) -> Dmp {
    assert!(
        a.len() <= u,
        "use dmp_eval_tail_ground to evaluate every variable"
    );
    if a.is_empty() {
        return f.clone();
    }
    if dmp_zero_p(f, u) {
        return dmp_zero(u - a.len());
    }
    let e = rec_eval_tail(f, 0, a, u, k).into_dmp();
    dmp_strip(e, u - a.len())
}

/// `dmp_eval_tail(f, A, u, K)` with `len(A) == u + 1`: the value at a point.
/// (SymPy returns `[]` rather than zero for the zero polynomial.)
pub fn dmp_eval_tail_ground(f: &Dmp, a: &[Coef], u: usize, k: &Dom) -> Coef {
    assert_eq!(a.len(), u + 1);
    if dmp_zero_p(f, u) {
        return k.zero();
    }
    match rec_eval_tail(f, 0, a, u, k) {
        Ev::C(c) => c,
        Ev::P(_) => unreachable!(),
    }
}

fn diff_eval_ev(g: &Dmp, m: usize, a: &Coef, v: usize, k: &Dom) -> Ev {
    eval_ev(&dmp_diff(g, m, v, k), a, v, k)
}

fn rec_diff_eval(g: &Dmp, m: usize, a: &Coef, v: usize, i: usize, j: usize, k: &Dom) -> Ev {
    if i == j {
        return diff_eval_ev(g, m, a, v, k);
    }
    let h = g
        .node()
        .iter()
        .map(|c| rec_diff_eval(c, m, a, v - 1, i + 1, j, k))
        .collect();
    Ev::P(strip_collected(h, v - 1))
}

/// `dmp_diff_eval_in(f, m, a, j, u, K)` for `u > 0`: differentiate `m`
/// times in `x_j` and evaluate at `a`.
pub fn dmp_diff_eval_in(f: &Dmp, m: usize, a: &Coef, j: usize, u: usize, k: &Dom) -> PResult<Dmp> {
    if j > u {
        return Err(PolyError::Other(format!(
            "-{u} <= j < {u} expected, got {j}"
        )));
    }
    if j == 0 {
        return Ok(dmp_eval(&dmp_diff(f, m, u, k), a, u, k));
    }
    Ok(rec_diff_eval(f, m, a, u, 0, j, k).into_dmp())
}

// -- truncation, content and primitive parts ------------------------------------------

/// `dup_trunc(f, p, K)`: reduce modulo `p` into the symmetric range. Only
/// `ZZ`, `ZZ_I` and `GF(p)` (whose elements' `%` is that of their values)
/// support `%` here; SymPy raises `TypeError` over `QQ`.
pub fn dup_trunc(f: &[Coef], p: &Coef, k: &Dom) -> PResult<Vec<Coef>> {
    if let (Dom::FF(..), Coef::Mod(m)) = (k, p) {
        if m.is_zero() {
            return Err(PolyError::ZeroDivision);
        }
        let g = f
            .iter()
            .map(|c| match c {
                Coef::Mod(a) => k.from_int(a.mod_floor(m)),
                c => c.clone(),
            })
            .collect();
        return Ok(dup_strip(g));
    }
    // `ZZ_I`: Gaussian division's remainder.
    if *k == Dom::ZZ_I {
        let g = f.iter().map(|c| k.rem(c, p)).collect::<PResult<Vec<_>>>()?;
        return Ok(dup_strip(g));
    }
    if *k != Dom::ZZ {
        if *k == Dom::QQ {
            return Err(PolyError::Type(
                "unsupported operand type(s) for %: 'PythonMPQ' and 'PythonMPQ'".into(),
            ));
        }
        return Err(PolyError::Type("unsupported operand type(s) for %".into()));
    }
    let p = p.as_int();
    if p.is_zero() {
        return Err(PolyError::ZeroDivision);
    }
    let half = p.div_floor(&BigInt::from(2));
    let g = f
        .iter()
        .map(|c| {
            let c = c.as_int();
            bela_par::work::charge_with(|| (c.bits().saturating_mul(p.bits()) >> 19) as usize);
            let c = c.mod_floor(p);
            Coef::Int(if c > half { c - p } else { c })
        })
        .collect();
    Ok(dup_strip(g))
}

/// `dmp_trunc(f, p, u, K)` for `u > 0`: reduce modulo a polynomial `p` in
/// `K[X']`.
pub fn dmp_trunc(f: &Dmp, p: &Dmp, u: usize, k: &Dom) -> PResult<Dmp> {
    let h = f
        .node()
        .iter()
        .map(|c| dmp_rem(c, p, u - 1, k))
        .collect::<PResult<_>>()?;
    Ok(dmp_strip(Dmp::N(h), u))
}

/// `dmp_ground_trunc(f, p, u, K)`.
pub fn dmp_ground_trunc(f: &Dmp, p: &Coef, u: usize, k: &Dom) -> PResult<Dmp> {
    if u == 0 {
        return Ok(Dmp::L(dup_trunc(f.leaf(), p, k)?));
    }
    let h = f
        .node()
        .iter()
        .map(|c| dmp_ground_trunc(c, p, u - 1, k))
        .collect::<PResult<_>>()?;
    Ok(dmp_strip(Dmp::N(h), u))
}

/// `dup_monic(f, K)`.
pub fn dup_monic(f: &[Coef], k: &Dom) -> PResult<Vec<Coef>> {
    if f.is_empty() {
        return Ok(vec![]);
    }
    let lc = dup_lc(f, k);
    if k.is_one(&lc) {
        Ok(f.to_vec())
    } else {
        dup_exquo_ground(f, &lc, k)
    }
}

/// `dmp_ground_monic(f, u, K)`.
pub fn dmp_ground_monic(f: &Dmp, u: usize, k: &Dom) -> PResult<Dmp> {
    if u == 0 {
        return Ok(Dmp::L(dup_monic(f.leaf(), k)?));
    }
    if dmp_zero_p(f, u) {
        return Ok(f.clone());
    }
    let lc = dmp_ground_lc(f, u, k);
    if k.is_one(&lc) {
        Ok(f.clone())
    } else {
        dmp_exquo_ground(f, &lc, u, k)
    }
}

/// `dup_content(f, K)`: the gcd of the coefficients.
pub fn dup_content(f: &[Coef], k: &Dom) -> Coef {
    let mut cont = k.zero();
    for c in f {
        cont = k.gcd(&cont, c);
        if *k != Dom::QQ && k.is_one(&cont) {
            break;
        }
    }
    cont
}

/// `dmp_ground_content(f, u, K)`.
pub fn dmp_ground_content(f: &Dmp, u: usize, k: &Dom) -> Coef {
    if u == 0 {
        return dup_content(f.leaf(), k);
    }
    if dmp_zero_p(f, u) {
        return k.zero();
    }
    let mut cont = k.zero();
    for c in f.node() {
        cont = k.gcd(&cont, &dmp_ground_content(c, u - 1, k));
        if *k != Dom::QQ && k.is_one(&cont) {
            break;
        }
    }
    cont
}

/// `dup_primitive(f, K)`: the content and the primitive part.
pub fn dup_primitive(f: &[Coef], k: &Dom) -> PResult<(Coef, Vec<Coef>)> {
    if f.is_empty() {
        return Ok((k.zero(), vec![]));
    }
    let cont = dup_content(f, k);
    if k.is_one(&cont) {
        return Ok((cont, f.to_vec()));
    }
    let g = dup_quo_ground(f, &cont, k)?;
    Ok((cont, g))
}

/// `dmp_ground_primitive(f, u, K)`.
pub fn dmp_ground_primitive(f: &Dmp, u: usize, k: &Dom) -> PResult<(Coef, Dmp)> {
    if u == 0 {
        let (c, g) = dup_primitive(f.leaf(), k)?;
        return Ok((c, Dmp::L(g)));
    }
    if dmp_zero_p(f, u) {
        return Ok((k.zero(), f.clone()));
    }
    let cont = dmp_ground_content(f, u, k);
    if k.is_one(&cont) {
        return Ok((cont, f.clone()));
    }
    let g = dmp_quo_ground(f, &cont, u, k)?;
    Ok((cont, g))
}

/// `dup_extract(f, g, K)`: divide out the common content.
pub fn dup_extract(f: &[Coef], g: &[Coef], k: &Dom) -> PResult<(Coef, Vec<Coef>, Vec<Coef>)> {
    let gcd = k.gcd(&dup_content(f, k), &dup_content(g, k));
    if k.is_one(&gcd) {
        return Ok((gcd, f.to_vec(), g.to_vec()));
    }
    let (f, g) = (dup_quo_ground(f, &gcd, k)?, dup_quo_ground(g, &gcd, k)?);
    Ok((gcd, f, g))
}

/// `dmp_ground_extract(f, g, u, K)`.
pub fn dmp_ground_extract(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> PResult<(Coef, Dmp, Dmp)> {
    let gcd = k.gcd(&dmp_ground_content(f, u, k), &dmp_ground_content(g, u, k));
    if k.is_one(&gcd) {
        return Ok((gcd, f.clone(), g.clone()));
    }
    let (f, g) = (
        dmp_quo_ground(f, &gcd, u, k)?,
        dmp_quo_ground(g, &gcd, u, k)?,
    );
    Ok((gcd, f, g))
}

/// `dup_real_imag(f, K)`: `f(x + I*y) = f1(x, y) + I*f2(x, y)`.
pub fn dup_real_imag(f: &[Coef], k: &Dom) -> (Dmp, Dmp) {
    let (mut f1, mut f2) = (dmp_zero(1), dmp_zero(1));
    if f.is_empty() {
        return (f1, f2);
    }
    let (one, zero) = (k.one(), k.zero());
    let g = Dmp::N(vec![
        Dmp::N(vec![Dmp::L(vec![one.clone(), zero])]),
        Dmp::N(vec![Dmp::L(vec![one]), Dmp::L(vec![])]),
    ]);
    let mut h = dmp_ground(&f[0], 2);
    for c in &f[1..] {
        h = dmp_mul(&h, &g, 2, k);
        h = dmp_add_term(&h, &dmp_ground(c, 1), 0, 2, k);
    }
    // `dup_to_raw_dict` on the level-2 list keeps every (truthy) entry.
    for (kk, hh) in h.node().iter().rev().enumerate() {
        match kk % 4 {
            0 => f1 = dmp_add(&f1, hh, 1, k),
            1 => f2 = dmp_add(&f2, hh, 1, k),
            2 => f1 = dmp_sub(&f1, hh, 1, k),
            _ => f2 = dmp_sub(&f2, hh, 1, k),
        }
    }
    (f1, f2)
}

// -- transformations ------------------------------------------------------------

/// `dup_mirror(f, K)`: `f(-x)` (unstripped, as SymPy's).
pub fn dup_mirror(f: &[Coef], k: &Dom) -> Vec<Coef> {
    let mut f = f.to_vec();
    let mut i = f.len() as i64 - 2;
    while i >= 0 {
        f[i as usize] = k.neg(&f[i as usize]);
        i -= 2;
    }
    f
}

/// `dup_scale(f, a, K)`: `f(a*x)` (unstripped, as SymPy's).
pub fn dup_scale(f: &[Coef], a: &Coef, k: &Dom) -> Vec<Coef> {
    let mut f = f.to_vec();
    let mut b = a.clone();
    for i in (0..f.len().saturating_sub(1)).rev() {
        f[i] = k.mul(&b, &f[i]);
        b = k.mul(&b, a);
    }
    f
}

/// `dup_shift(f, a, K)`: `f(x + a)`.
pub fn dup_shift(f: &[Coef], a: &Coef, k: &Dom) -> Vec<Coef> {
    let mut f = f.to_vec();
    let n = f.len().saturating_sub(1);
    for i in (1..=n).rev() {
        for j in 0..i {
            f[j + 1] = k.add(&f[j + 1], &k.mul(a, &f[j]));
        }
    }
    f
}

/// `dmp_shift(f, a, u, K)`: `f(x_0 + a_0, ..., x_u + a_u)`.
pub fn dmp_shift(f: &Dmp, a: &[Coef], u: usize, k: &Dom) -> Dmp {
    if u == 0 {
        return Dmp::L(dup_shift(f.leaf(), &a[0], k));
    }
    if dmp_zero_p(f, u) {
        return f.clone();
    }
    let (a0, a1) = (&a[0], &a[1..]);
    let mut fv: Vec<Dmp> = if a1.iter().any(|c| !c.is_zero()) {
        f.node()
            .iter()
            .map(|c| dmp_shift(c, a1, u - 1, k))
            .collect()
    } else {
        f.node().clone()
    };
    if !a0.is_zero() {
        let n = fv.len() - 1;
        for i in (1..=n).rev() {
            for j in 0..i {
                let afj = dmp_mul_ground(&fv[j], a0, u - 1, k);
                fv[j + 1] = dmp_add(&fv[j + 1], &afj, u - 1, k);
            }
        }
    }
    dmp_strip(Dmp::N(fv), u)
}

/// `dup_transform(f, p, q, K)`: `q**n * f(p/q)`.
pub fn dup_transform(f: &[Coef], p: &[Coef], q: &[Coef], k: &Dom) -> Vec<Coef> {
    if f.is_empty() {
        return vec![];
    }
    let n = f.len() - 1;
    let mut h = vec![f[0].clone()];
    let mut qs = vec![vec![k.one()]];
    for _ in 0..n {
        let next = dup_mul(qs.last().unwrap(), q, k);
        qs.push(next);
    }
    for (c, qq) in f[1..].iter().zip(&qs[1..]) {
        h = dup_mul(&h, p, k);
        let qq = dup_mul_ground(qq, c, k);
        h = dup_add(&h, &qq, k);
    }
    h
}

/// `dup_compose(f, g, K)`: `f(g)`.
pub fn dup_compose(f: &[Coef], g: &[Coef], k: &Dom) -> Vec<Coef> {
    if g.len() <= 1 {
        return dup_strip(vec![dup_eval(f, &dup_lc(g, k), k)]);
    }
    if f.is_empty() {
        return vec![];
    }
    let mut h = vec![f[0].clone()];
    for c in &f[1..] {
        h = dup_mul(&h, g, k);
        h = dup_add_term(&h, c, 0, k);
    }
    h
}

/// `dmp_compose(f, g, u, K)`: `f(g, x_1, ..., x_u)`.
pub fn dmp_compose(f: &Dmp, g: &Dmp, u: usize, k: &Dom) -> Dmp {
    if u == 0 {
        return Dmp::L(dup_compose(f.leaf(), g.leaf(), k));
    }
    if dmp_zero_p(f, u) {
        return f.clone();
    }
    let fv = f.node();
    let mut h = Dmp::N(vec![fv[0].clone()]);
    for c in &fv[1..] {
        h = dmp_mul(&h, g, u, k);
        h = dmp_add_term(&h, c, 0, u, k);
    }
    h
}

/// The candidate right component `h` (monic, degree `s`, no constant
/// term) of `f = g(h)`: the first `s` coefficients of the approximate
/// `r`-th root of `f / lc(f)`, `r = n / s`, by the power recurrence
/// `b_i = 1/(i r lc) * sum_{j<i} (i - (r + 1) j) a_{i-j} b_j`
/// (`a_m`, `b_m` the coefficients of `x^(n-m)` in `f` and `x^(s-m)` in
/// `h`). SymPy's `_dup_right_decompose` weights the terms by `i - r j`,
/// which agrees only for `i = 1`, so it misses every right component of
/// degree 3 or more. `None` when a division is inexact in a ring: then
/// no `h` with coefficients in the ring exists.
fn dup_right_decompose(f: &[Coef], s: usize, k: &Dom) -> PResult<Option<Vec<Coef>>> {
    let n = f.len() - 1;
    let lc = dup_lc(f, k);
    let fd: HashMap<usize, Coef> = dup_to_raw_dict(f).into_iter().collect();
    let mut g: HashMap<usize, Coef> = HashMap::from([(s, k.one())]);
    let r = n / s;
    for i in 1..s {
        let mut coeff = k.zero();
        for j in 0..i {
            let (Some(fc), Some(gc)) = (fd.get(&(n + j - i)), g.get(&(s - j))) else {
                continue;
            };
            let w = k.from_int(i as i64 - ((r + 1) * j) as i64);
            coeff = k.add(&coeff, &k.mul(&k.mul(&w, fc), gc));
        }
        let d = k.mul(&k.from_int((i * r) as i64), &lc);
        let c = if k.is_field() {
            k.quo(&coeff, &d)?
        } else {
            match k.exquo(&coeff, &d) {
                Ok(c) => c,
                Err(PolyError::ExactQuotientFailed) => return Ok(None),
                Err(e) => return Err(e),
            }
        };
        g.insert(s - i, c);
    }
    Ok(Some(dup_from_raw_dict(&g, k)))
}

/// A monic rational component may not be integral. Clear the least common
/// denominator to get a primitive integer component. Every integer right
/// component of this degree, after removing its constant term, is an integer
/// multiple of this one. Thus if an integer outer component exists at all, it
/// also exists for this primitive choice.
fn dup_primitive_right_decompose(f: &[Coef], s: usize) -> PResult<Option<Vec<Coef>>> {
    let qf = f
        .iter()
        .map(|c| Dom::QQ.convert_from(c, &Dom::ZZ))
        .collect::<PResult<Vec<_>>>()?;
    let Some(h) = dup_right_decompose(&qf, s, &Dom::QQ)? else {
        return Ok(None);
    };
    let denominator = h
        .iter()
        .map(|c| match c {
            Coef::Rat(q) => q.denom(),
            _ => unreachable!("QQ coefficient"),
        })
        .fold(BigInt::from(1), |acc, d| acc.lcm(d));
    Ok(Some(
        h.into_iter()
            .map(|c| match c {
                Coef::Rat(q) => Coef::Int(q.numer() * (&denominator / q.denom())),
                _ => unreachable!("QQ coefficient"),
            })
            .collect(),
    ))
}

fn dup_left_decompose(f: &[Coef], h: &[Coef], k: &Dom) -> PResult<Option<Vec<Coef>>> {
    let mut g = HashMap::new();
    let (mut f, mut i) = (f.to_vec(), 0);
    while !f.is_empty() {
        let (q, r) = dup_div(&f, h, k)?;
        if dup_degree(&r) > 0 {
            return Ok(None);
        }
        g.insert(i, dup_lc(&r, k));
        f = q;
        i += 1;
    }
    Ok(Some(dup_from_raw_dict(&g, k)))
}

fn dup_decompose_step(f: &[Coef], k: &Dom) -> PResult<Option<(Vec<Coef>, Vec<Coef>)>> {
    let df = f.len() as i64 - 1;
    for s in 2..df {
        if df % s != 0 {
            continue;
        }
        let h = match dup_right_decompose(f, s as usize, k)? {
            None if matches!(k, Dom::ZZ) => dup_primitive_right_decompose(f, s as usize)?,
            h => h,
        };
        let Some(h) = h else { continue };
        if let Some(g) = dup_left_decompose(f, &h, k)? {
            return Ok(Some((g, h)));
        }
    }
    Ok(None)
}

/// `dup_decompose(f, K)`: functional decomposition `f = f_1(f_2(...f_n))`.
pub fn dup_decompose(f: &[Coef], k: &Dom) -> PResult<Vec<Vec<Coef>>> {
    let mut fs = vec![];
    let mut f = f.to_vec();
    while let Some((g, h)) = dup_decompose_step(&f, k)? {
        f = g;
        fs.insert(0, h);
    }
    fs.insert(0, f);
    Ok(fs)
}

/// `dup_sign_variations(f, K)`: over `ZZ`, `QQ`, `RR`, real algebraic
/// fields and `K[t]`/`K(t)` for one transcendental real number `t` over
/// `ZZ` or `QQ`; any other domain is a `DomainError`.
pub fn dup_sign_variations(f: &[Coef], k: &Dom) -> PResult<usize> {
    let supported = match k {
        Dom::ZZ | Dom::QQ | Dom::RR(_) => true,
        // `K.ext.is_comparable`.
        Dom::Alg(d) => d.generator.0.alg_is_negative(&[]).is_some(),
        Dom::Poly(r) | Dom::Frac(r) => {
            r.symbols.len() == 1
                && matches!(r.dom, Dom::ZZ | Dom::QQ)
                && r.symbols[0].0.is_transcendental_real()
        }
        _ => false,
    };
    if !supported {
        return Err(PolyError::Domain(format!(
            "sign variation counting not supported over {}",
            k.name()
        )));
    }
    // Over a real algebraic field, the sign of the number itself
    // (`is_negative_sympy`), not of its leading coefficient.
    let is_negative = |a: &Coef| match (k, a) {
        (Dom::Alg(d), Coef::Alg(v)) => d
            .generator
            .0
            .alg_is_negative(v)
            .unwrap_or_else(|| k.is_negative(a)),
        _ => k.is_negative(a),
    };
    let (mut prev, mut n) = (k.zero(), 0);
    for coeff in f {
        if is_negative(&k.mul(coeff, &prev)) {
            n += 1;
        }
        if !coeff.is_zero() {
            prev = coeff.clone();
        }
    }
    Ok(n)
}

/// `dup_clear_denoms(f, K0, K1, convert)`: `(common, common*f)`, with the
/// result in `K1` (by default the ring of `K0`) when `convert` is set.
pub fn dup_clear_denoms(
    f: &[Coef],
    k0: &Dom,
    k1: Option<&Dom>,
    convert: bool,
) -> (Coef, Vec<Coef>) {
    let k1 = &k1.cloned().unwrap_or(if k0.has_assoc_ring() {
        k0.get_ring()
    } else {
        k0.clone()
    });
    let mut common = k1.one();
    for c in f {
        common = k1.lcm(&common, &k0.denom(c).to_ring());
    }
    let into = |g: Vec<Coef>, from: &Dom| {
        if convert {
            dup_convert(&g, from, k1)
        } else {
            dup_convert(&g, from, k0)
        }
    };
    if k1.is_one(&common) {
        return (common, into(f.to_vec(), k0));
    }
    let g = f
        .iter()
        .map(|c| {
            let (num, den) = (k0.numer(c).to_ring(), k0.denom(c).to_ring());
            let factor = crate::domain::or_stopped(k1.quo(&common, &den), || k1.one());
            k1.mul(&num, &factor)
        })
        .collect();
    (common, into(g, k1))
}

fn rec_clear_denoms(g: &Dmp, v: usize, k0: &Dom, k1: &Dom) -> Coef {
    let mut common = k1.one();
    match g {
        Dmp::L(cs) => {
            for c in cs {
                common = k1.lcm(&common, &k0.denom(c).to_ring());
            }
        }
        Dmp::N(cs) => {
            for c in cs {
                common = k1.lcm(&common, &rec_clear_denoms(c, v - 1, k0, k1));
            }
        }
    }
    common
}

/// `dmp_clear_denoms(f, u, K0, K1, convert)`.
pub fn dmp_clear_denoms(
    f: &Dmp,
    u: usize,
    k0: &Dom,
    k1: Option<&Dom>,
    convert: bool,
) -> (Coef, Dmp) {
    if u == 0 {
        let (c, g) = dup_clear_denoms(f.leaf(), k0, k1, convert);
        return (c, Dmp::L(g));
    }
    let k1 = &k1.cloned().unwrap_or(if k0.has_assoc_ring() {
        k0.get_ring()
    } else {
        k0.clone()
    });
    let common = rec_clear_denoms(f, u, k0, k1);
    let f = if k1.is_one(&common) {
        f.clone()
    } else {
        let c = k0
            .convert_from(&common, k1)
            .expect("ring element converts to its field");
        dmp_mul_ground(f, &c, u, k0)
    };
    if convert {
        (common, dmp_convert(&f, u, k0, k1))
    } else {
        (common, f)
    }
}

pub mod composition_source;
pub mod integer_source;
pub mod reversion;

/// `dup_revert(f, n, K)`: the series inverse of `f` modulo `x**n`.
pub fn dup_revert(f: &[Coef], n: usize, k: &Dom) -> PResult<Vec<Coef>> {
    let mut g = vec![k.revert(&dup_tc(f, k))?];
    if n == 0 {
        return Err(PolyError::Value("expected a positive input".into()));
    }
    let mut h = vec![k.one(), k.zero(), k.zero()];
    let steps = (n as f64).log2().ceil() as usize;
    for _ in 0..steps {
        let a = dup_mul_ground(&g, &k.from_int(2), k);
        let b = dup_mul(f, &dup_sqr(&g, k), k);
        g = dup_rem(&dup_sub(&a, &b, k), &h, k)?;
        let dh = dup_degree(&h) as usize;
        h = dup_lshift(&h, dh, k);
    }
    Ok(g)
}
