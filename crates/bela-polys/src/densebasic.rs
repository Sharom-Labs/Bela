//! Basic tools for dense recursive polynomials in `K[x]` or `K[X]`, from
//! `sympy/polys/densebasic.py`.
//!
//! A univariate polynomial (`dup`) is a list of coefficients, highest
//! degree first, with no leading zeros. A multivariate polynomial (`dmp`)
//! in `u + 1` variables is a list of polynomials in `u` variables. Degrees
//! of zero polynomials are [`NINF`] (SymPy's `-oo`).

use std::cmp::Ordering;
use std::collections::HashMap;

use num_integer::Integer as _;

use crate::domain::{Coef, Dom};

/// SymPy's `float('-inf')`, the degree of the zero polynomial.
pub const NINF: i64 = i64::MIN;

/// A dense polynomial in `u + 1` variables: `L` at `u == 0`, else `N`.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Dmp {
    L(Vec<Coef>),
    N(Vec<Dmp>),
}

/// An exponent vector.
pub type Monom = Vec<usize>;

impl Dmp {
    pub fn leaf(&self) -> &Vec<Coef> {
        match self {
            Dmp::L(v) => v,
            Dmp::N(_) => panic!("expected a univariate polynomial"),
        }
    }

    pub fn node(&self) -> &Vec<Dmp> {
        match self {
            Dmp::N(v) => v,
            Dmp::L(_) => panic!("expected a multivariate polynomial"),
        }
    }

    pub fn into_leaf(self) -> Vec<Coef> {
        match self {
            Dmp::L(v) => v,
            Dmp::N(_) => panic!("expected a univariate polynomial"),
        }
    }

    pub fn into_node(self) -> Vec<Dmp> {
        match self {
            Dmp::N(v) => v,
            Dmp::L(_) => panic!("expected a multivariate polynomial"),
        }
    }

    /// `len(f)`.
    pub fn len(&self) -> usize {
        match self {
            Dmp::L(v) => v.len(),
            Dmp::N(v) => v.len(),
        }
    }

    /// `not f`: the empty list.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// `dup_LC(f, K)`.
pub fn dup_lc(f: &[Coef], k: &Dom) -> Coef {
    f.first().cloned().unwrap_or_else(|| k.zero())
}

/// `dup_TC(f, K)`.
pub fn dup_tc(f: &[Coef], k: &Dom) -> Coef {
    f.last().cloned().unwrap_or_else(|| k.zero())
}

/// `dmp_LC(f, K)` for `u > 0`: the leading coefficient, a polynomial in `u`
/// variables.
pub fn dmp_lc(f: &Dmp, u: usize) -> Dmp {
    match f.node().first() {
        Some(c) => c.clone(),
        None => dmp_zero(u - 1),
    }
}

/// `dmp_TC(f, K)` for `u > 0`.
pub fn dmp_tc(f: &Dmp, u: usize) -> Dmp {
    match f.node().last() {
        Some(c) => c.clone(),
        None => dmp_zero(u - 1),
    }
}

/// `dmp_ground_LC(f, u, K)`.
pub fn dmp_ground_lc(f: &Dmp, u: usize, k: &Dom) -> Coef {
    let mut f = f;
    let empty = Dmp::L(vec![]);
    for _ in 0..u {
        f = f.node().first().unwrap_or(&empty);
        if f.is_empty() {
            return k.zero();
        }
    }
    match f {
        Dmp::L(v) => dup_lc(v, k),
        Dmp::N(_) => k.zero(),
    }
}

/// `dmp_ground_TC(f, u, K)`.
pub fn dmp_ground_tc(f: &Dmp, u: usize, k: &Dom) -> Coef {
    let mut f = f;
    let empty = Dmp::L(vec![]);
    for _ in 0..u {
        f = f.node().last().unwrap_or(&empty);
        if f.is_empty() {
            return k.zero();
        }
    }
    match f {
        Dmp::L(v) => dup_tc(v, k),
        Dmp::N(_) => k.zero(),
    }
}

/// `dmp_true_LT(f, u, K)`: the leading term's monomial and coefficient.
pub fn dmp_true_lt(f: &Dmp, u: usize, k: &Dom) -> (Monom, Coef) {
    let mut monom = Vec::with_capacity(u + 1);
    let mut f = f.clone();
    for v in (0..u).rev() {
        monom.push(f.len().saturating_sub(1));
        f = match f.node().first() {
            Some(c) => c.clone(),
            None => dmp_zero(v),
        };
    }
    let lf = f.leaf();
    monom.push(lf.len().saturating_sub(1));
    (monom, dup_lc(lf, k))
}

/// `dup_degree(f)`.
pub fn dup_degree(f: &[Coef]) -> i64 {
    if f.is_empty() {
        NINF
    } else {
        f.len() as i64 - 1
    }
}

/// `dmp_degree(f, u)`.
pub fn dmp_degree(f: &Dmp, u: usize) -> i64 {
    if dmp_zero_p(f, u) {
        NINF
    } else {
        f.len() as i64 - 1
    }
}

fn rec_degree_in(g: &Dmp, v: usize, i: usize, j: usize) -> i64 {
    if i == j {
        return dmp_degree(g, v);
    }
    g.node()
        .iter()
        .map(|c| rec_degree_in(c, v - 1, i + 1, j))
        .max()
        .unwrap_or(NINF)
}

/// `dmp_degree_in(f, j, u)`: the degree in `x_j`.
pub fn dmp_degree_in(f: &Dmp, j: usize, u: usize) -> i64 {
    if j == 0 {
        return dmp_degree(f, u);
    }
    assert!(j <= u, "0 <= j <= {u} expected, got {j}");
    rec_degree_in(f, u, 0, j)
}

fn rec_degree_list(g: &Dmp, v: usize, i: usize, degs: &mut [i64]) {
    degs[i] = degs[i].max(dmp_degree(g, v));
    if v > 0 {
        for c in g.node() {
            rec_degree_list(c, v - 1, i + 1, degs);
        }
    }
}

/// `dmp_degree_list(f, u)`.
pub fn dmp_degree_list(f: &Dmp, u: usize) -> Vec<i64> {
    let mut degs = vec![NINF; u + 1];
    rec_degree_list(f, u, 0, &mut degs);
    degs
}

/// `dup_strip(f)`: drop leading zeros.
pub fn dup_strip(mut f: Vec<Coef>) -> Vec<Coef> {
    let i = f.iter().take_while(|c| c.is_zero()).count();
    if i > 0 {
        f.drain(..i);
    }
    f
}

/// `dmp_strip(f, u)`.
pub fn dmp_strip(f: Dmp, u: usize) -> Dmp {
    if u == 0 {
        return Dmp::L(dup_strip(f.into_leaf()));
    }
    if dmp_zero_p(&f, u) {
        return f;
    }
    let mut v = f.into_node();
    let i = v.iter().take_while(|c| dmp_zero_p(c, u - 1)).count();
    if i == v.len() {
        return dmp_zero(u);
    }
    v.drain(..i);
    Dmp::N(v)
}

/// `dup_reverse(f)`.
pub fn dup_reverse(f: &[Coef]) -> Vec<Coef> {
    dup_strip(f.iter().rev().cloned().collect())
}

/// `dup_convert(f, K0, K1)`.
pub fn dup_convert(f: &[Coef], k0: &Dom, k1: &Dom) -> Vec<Coef> {
    if k0 == k1 {
        return f.to_vec();
    }
    dup_strip(
        f.iter()
            .map(|c| crate::domain::or_stopped(k1.convert_from(c, k0), || k1.one()))
            .collect(),
    )
}

/// `dmp_convert(f, u, K0, K1)`.
pub fn dmp_convert(f: &Dmp, u: usize, k0: &Dom, k1: &Dom) -> Dmp {
    if u == 0 {
        return Dmp::L(dup_convert(f.leaf(), k0, k1));
    }
    if k0 == k1 {
        return f.clone();
    }
    dmp_strip(
        Dmp::N(
            f.node()
                .iter()
                .map(|c| dmp_convert(c, u - 1, k0, k1))
                .collect(),
        ),
        u,
    )
}

/// Fallible univariate domain conversion, including numerical range errors.
pub fn dup_try_convert(f: &[Coef], k0: &Dom, k1: &Dom) -> crate::domain::PResult<Vec<Coef>> {
    if k0 == k1 {
        return Ok(f.to_vec());
    }
    let coefficients = f
        .iter()
        .map(|c| k1.convert_from(c, k0))
        .collect::<crate::domain::PResult<Vec<_>>>()?;
    Ok(dup_strip(coefficients))
}

/// Fallible domain conversion for coefficients whose exact representation
/// can fail (notably real-field values with astronomical exponents).
pub fn dmp_try_convert(f: &Dmp, u: usize, k0: &Dom, k1: &Dom) -> crate::domain::PResult<Dmp> {
    if k0 == k1 {
        return Ok(f.clone());
    }
    if u == 0 {
        return Ok(Dmp::L(dup_try_convert(f.leaf(), k0, k1)?));
    }
    let coefficients = f
        .node()
        .iter()
        .map(|c| dmp_try_convert(c, u - 1, k0, k1))
        .collect::<crate::domain::PResult<Vec<_>>>()?;
    Ok(dmp_strip(Dmp::N(coefficients), u))
}

/// `dup_nth(f, n, K)`: the coefficient of `x**n`.
pub fn dup_nth(f: &[Coef], n: usize, k: &Dom) -> Coef {
    if n >= f.len() {
        k.zero()
    } else {
        f[f.len() - 1 - n].clone()
    }
}

/// `dmp_nth(f, n, u, K)`.
pub fn dmp_nth(f: &Dmp, n: usize, u: usize) -> Dmp {
    let v = f.node();
    if n >= v.len() {
        dmp_zero(u - 1)
    } else {
        v[v.len() - 1 - n].clone()
    }
}

/// `dmp_ground_nth(f, N, u, K)`.
pub fn dmp_ground_nth(f: &Dmp, n: &[usize], u: usize, k: &Dom) -> Coef {
    let mut f = f;
    for (i, &m) in n.iter().enumerate() {
        if m >= f.len() {
            return k.zero();
        }
        let d = dmp_degree(f, u - i);
        let d = if d == NINF { -1 } else { d };
        // Python indexing: `f[-1]` is the last entry (for the zero polynomial).
        let idx = d - m as i64;
        let idx = if idx < 0 { f.len() as i64 + idx } else { idx } as usize;
        match f {
            Dmp::N(v) => f = &v[idx],
            Dmp::L(v) => return v[idx].clone(),
        }
    }
    unreachable!("N has u + 1 entries")
}

/// `dmp_zero_p(f, u)`.
pub fn dmp_zero_p(f: &Dmp, u: usize) -> bool {
    let mut f = f;
    for _ in 0..u {
        match f {
            Dmp::N(v) if v.len() == 1 => f = &v[0],
            _ => return false,
        }
    }
    f.is_empty()
}

/// `dmp_zero(u)`.
pub fn dmp_zero(u: usize) -> Dmp {
    let mut r = Dmp::L(vec![]);
    for _ in 0..u {
        r = Dmp::N(vec![r]);
    }
    r
}

/// `dmp_one_p(f, u, K)`.
pub fn dmp_one_p(f: &Dmp, u: usize, k: &Dom) -> bool {
    dmp_ground_p(f, Some(&k.one()), u)
}

/// `dmp_one(u, K)`.
pub fn dmp_one(u: usize, k: &Dom) -> Dmp {
    dmp_ground(&k.one(), u)
}

/// `dmp_ground_p(f, c, u)`: whether `f` is the constant `c` (any constant
/// for `c = None`).
pub fn dmp_ground_p(f: &Dmp, c: Option<&Coef>, u: usize) -> bool {
    if let Some(c) = c {
        if c.is_zero() {
            return dmp_zero_p(f, u);
        }
    }
    let mut f = f;
    for _ in 0..u {
        match f {
            Dmp::N(v) if v.len() == 1 => f = &v[0],
            _ => return false,
        }
    }
    let l = f.leaf();
    match c {
        None => l.len() <= 1,
        Some(c) => l.len() == 1 && l[0] == *c,
    }
}

/// `dmp_ground(c, u)`.
pub fn dmp_ground(c: &Coef, u: usize) -> Dmp {
    if c.is_zero() {
        return dmp_zero(u);
    }
    let mut r = Dmp::L(vec![c.clone()]);
    for _ in 0..u {
        r = Dmp::N(vec![r]);
    }
    r
}

/// `dmp_zeros(n, u, K)` for `u >= 0`.
pub fn dmp_zeros(n: usize, u: usize) -> Vec<Dmp> {
    vec![dmp_zero(u); n]
}

/// `dmp_grounds(c, n, u)` for `u >= 0`.
pub fn dmp_grounds(c: &Coef, n: usize, u: usize) -> Vec<Dmp> {
    vec![dmp_ground(c, u); n]
}

/// `dmp_negative_p(f, u, K)` and `dmp_positive_p(f, u, K)`.
pub fn dmp_negative_p(f: &Dmp, u: usize, k: &Dom) -> bool {
    k.is_negative(&dmp_ground_lc(f, u, k))
}

pub fn dmp_positive_p(f: &Dmp, u: usize, k: &Dom) -> bool {
    k.is_positive(&dmp_ground_lc(f, u, k))
}

/// `dup_from_raw_dict(f, K)`: from `{exponent: coefficient}`.
pub fn dup_from_raw_dict(f: &HashMap<usize, Coef>, k: &Dom) -> Vec<Coef> {
    let Some(&n) = f.keys().max() else {
        return vec![];
    };
    // Sparse terms of a high degree (`exp(4000000*I*pi*x)` in its
    // generator `exp(I*pi*x)`) fill millions of places with one zero.
    let mut dense = vec![k.zero(); n + 1];
    for (&i, c) in f {
        dense[n - i] = c.clone();
    }
    dup_strip(dense)
}

/// `dup_to_raw_dict(f)`: the nonzero coefficients by degree, ascending.
pub fn dup_to_raw_dict(f: &[Coef]) -> Vec<(usize, Coef)> {
    let n = f.len();
    (0..n)
        .filter(|&k| !f[n - 1 - k].is_zero())
        .map(|k| (k, f[n - 1 - k].clone()))
        .collect()
}

/// `dmp_from_dict(f, u, K)`: from `{monomial: coefficient}` terms.
pub fn dmp_from_dict(f: &[(Monom, Coef)], u: usize, k: &Dom) -> Dmp {
    // With many generators a dense polynomial is large however few terms it has.
    bela_par::work::leave_sometimes();
    if u == 0 {
        let Some(n) = f.iter().map(|(m, _)| m[0]).max() else {
            return Dmp::L(vec![]);
        };
        // A later term of the same degree replaces an earlier one, as in a
        // dict.
        let mut dense = vec![k.zero(); n + 1];
        for (m, c) in f {
            dense[n - m[0]] = c.clone();
        }
        return Dmp::L(dup_strip(dense));
    }
    if f.is_empty() {
        return dmp_zero(u);
    }
    let mut coeffs: HashMap<usize, Vec<(Monom, Coef)>> = HashMap::new();
    for (monom, coeff) in f {
        coeffs
            .entry(monom[0])
            .or_default()
            .push((monom[1..].to_vec(), coeff.clone()));
    }
    let n = *coeffs.keys().max().expect("nonempty");
    let h = (0..=n)
        .rev()
        .map(|i| match coeffs.get(&i) {
            Some(c) => dmp_from_dict(c, u - 1, k),
            None => dmp_zero(u - 1),
        })
        .collect();
    dmp_strip(Dmp::N(h), u)
}

/// `dmp_to_dict(f, u)`: the nonzero terms, in SymPy's order (increasing
/// leading exponent).
pub fn dmp_to_dict(f: &Dmp, u: usize) -> Vec<(Monom, Coef)> {
    let mut out = Vec::new();
    rec_to_dict(f, u, &mut Vec::new(), &mut out);
    out
}

fn rec_to_dict(f: &Dmp, u: usize, prefix: &mut Monom, out: &mut Vec<(Monom, Coef)>) {
    match f {
        Dmp::L(v) => {
            let n = v.len();
            for kk in 0..n {
                let c = &v[n - 1 - kk];
                if !c.is_zero() {
                    let mut m = prefix.clone();
                    m.push(kk);
                    out.push((m, c.clone()));
                }
            }
        }
        Dmp::N(v) => {
            let n = dmp_degree(f, u);
            if n == NINF {
                return;
            }
            let n = n as usize;
            for kk in 0..=n {
                prefix.push(kk);
                rec_to_dict(&v[n - kk], u - 1, prefix, out);
                prefix.pop();
            }
        }
    }
}

/// `dmp_to_dict(f, u, K, zero=True)`: with the zero polynomial as one zero
/// term.
pub fn dmp_to_dict_zero(f: &Dmp, u: usize, k: &Dom) -> Vec<(Monom, Coef)> {
    if dmp_zero_p(f, u) {
        return vec![(vec![0; u + 1], k.zero())];
    }
    dmp_to_dict(f, u)
}

/// `dmp_swap(f, i, j, u, K)`: swap `x_i` and `x_j`.
pub fn dmp_swap(f: &Dmp, i: usize, j: usize, u: usize, k: &Dom) -> Dmp {
    assert!(i <= u && j <= u, "0 <= i < j <= {u} expected");
    if i == j {
        return f.clone();
    }
    let h: Vec<(Monom, Coef)> = dmp_to_dict(f, u)
        .into_iter()
        .map(|(mut m, c)| {
            m.swap(i, j);
            (m, c)
        })
        .collect();
    dmp_from_dict(&h, u, k)
}

/// `dmp_permute(f, P, u, K)`.
pub fn dmp_permute(f: &Dmp, p: &[usize], u: usize, k: &Dom) -> Dmp {
    let h: Vec<(Monom, Coef)> = dmp_to_dict(f, u)
        .into_iter()
        .map(|(m, c)| {
            let mut new = vec![0; m.len()];
            for (e, &pi) in m.iter().zip(p) {
                new[pi] = *e;
            }
            (new, c)
        })
        .collect();
    dmp_from_dict(&h, u, k)
}

/// `dmp_nest(f, l, K)`: `f` (in `K[x]`) as a polynomial at level `l`,
/// in the innermost variable.
pub fn dmp_nest(f: &[Coef], l: usize) -> Dmp {
    let mut r = Dmp::L(f.to_vec());
    for _ in 0..l {
        r = Dmp::N(vec![r]);
    }
    r
}

/// `dmp_raise(f, l, u, K)`: add `l` variables at the end.
pub fn dmp_raise(f: &Dmp, l: usize, u: usize) -> Dmp {
    if l == 0 {
        return f.clone();
    }
    if u == 0 {
        let v = f.leaf();
        if v.is_empty() {
            return dmp_zero(l);
        }
        return Dmp::N(v.iter().map(|c| dmp_ground(c, l - 1)).collect());
    }
    Dmp::N(f.node().iter().map(|c| dmp_raise(c, l, u - 1)).collect())
}

/// `dup_deflate(f, K)`: `(g, f(x**(1/g)))` for the largest `g`.
pub fn dup_deflate(f: &[Coef]) -> (usize, Vec<Coef>) {
    if dup_degree(f) <= 0 {
        return (1, f.to_vec());
    }
    let mut g = 0usize;
    for i in 0..f.len() {
        if f[f.len() - 1 - i].is_zero() {
            continue;
        }
        g = g.gcd(&i);
        if g == 1 {
            return (1, f.to_vec());
        }
    }
    (g, f.iter().step_by(g).cloned().collect())
}

/// `dmp_deflate(f, u, K)`.
pub fn dmp_deflate(f: &Dmp, u: usize, k: &Dom) -> (Vec<usize>, Dmp) {
    if dmp_zero_p(f, u) {
        return (vec![1; u + 1], f.clone());
    }
    let terms = dmp_to_dict(f, u);
    let mut b = vec![0usize; u + 1];
    for (m, _) in &terms {
        for (i, e) in m.iter().enumerate() {
            b[i] = b[i].gcd(e);
        }
    }
    for x in &mut b {
        if *x == 0 {
            *x = 1;
        }
    }
    if b.iter().all(|&x| x == 1) {
        return (b, f.clone());
    }
    let h: Vec<(Monom, Coef)> = terms
        .into_iter()
        .map(|(m, c)| (m.iter().zip(&b).map(|(a, bb)| a / bb).collect(), c))
        .collect();
    (b.clone(), dmp_from_dict(&h, u, k))
}

/// `dup_multi_deflate(polys, K)`.
pub fn dup_multi_deflate(polys: &[Vec<Coef>]) -> (usize, Vec<Vec<Coef>>) {
    let mut big_g = 0usize;
    for p in polys {
        if dup_degree(p) <= 0 {
            return (1, polys.to_vec());
        }
        let mut g = 0usize;
        for i in 0..p.len() {
            if p[p.len() - 1 - i].is_zero() {
                continue;
            }
            g = g.gcd(&i);
            if g == 1 {
                return (1, polys.to_vec());
            }
        }
        big_g = big_g.gcd(&g);
    }
    (
        big_g,
        polys
            .iter()
            .map(|p| p.iter().step_by(big_g).cloned().collect())
            .collect(),
    )
}

/// `dmp_multi_deflate(polys, u, K)`.
pub fn dmp_multi_deflate(polys: &[Dmp], u: usize, k: &Dom) -> (Vec<usize>, Vec<Dmp>) {
    if u == 0 {
        let leaves: Vec<Vec<Coef>> = polys.iter().map(|p| p.leaf().clone()).collect();
        let (m, h) = dup_multi_deflate(&leaves);
        return (vec![m], h.into_iter().map(Dmp::L).collect());
    }
    let mut fs = Vec::with_capacity(polys.len());
    let mut b = vec![0usize; u + 1];
    for p in polys {
        let f = dmp_to_dict(p, u);
        if !dmp_zero_p(p, u) {
            for (m, _) in &f {
                for (i, e) in m.iter().enumerate() {
                    b[i] = b[i].gcd(e);
                }
            }
        }
        fs.push(f);
    }
    for x in &mut b {
        if *x == 0 {
            *x = 1;
        }
    }
    if b.iter().all(|&x| x == 1) {
        return (b, polys.to_vec());
    }
    let h = fs
        .into_iter()
        .map(|f| {
            let t: Vec<(Monom, Coef)> = f
                .into_iter()
                .map(|(m, c)| (m.iter().zip(&b).map(|(a, bb)| a / bb).collect(), c))
                .collect();
            dmp_from_dict(&t, u, k)
        })
        .collect();
    (b, h)
}

/// `dup_inflate(f, m, K)`: `f(x**m)`.
pub fn dup_inflate(f: &[Coef], m: usize, k: &Dom) -> Vec<Coef> {
    assert!(m > 0, "'m' must be positive, got {m}");
    if m == 1 || f.is_empty() {
        return f.to_vec();
    }
    let mut result = vec![f[0].clone()];
    for c in &f[1..] {
        result.extend(std::iter::repeat_n(k.zero(), m - 1));
        result.push(c.clone());
    }
    result
}

fn rec_inflate(g: &Dmp, m: &[usize], v: usize, i: usize, k: &Dom) -> Dmp {
    if v == 0 {
        return Dmp::L(dup_inflate(g.leaf(), m[i], k));
    }
    assert!(m[i] > 0, "all M[i] must be positive, got {}", m[i]);
    let g: Vec<Dmp> = g
        .node()
        .iter()
        .map(|c| rec_inflate(c, m, v - 1, i + 1, k))
        .collect();
    let mut result = Vec::new();
    for (idx, c) in g.into_iter().enumerate() {
        if idx > 0 {
            for _ in 1..m[i] {
                result.push(dmp_zero(v - 1));
            }
        }
        result.push(c);
    }
    Dmp::N(result)
}

/// `dmp_inflate(f, M, u, K)`.
pub fn dmp_inflate(f: &Dmp, m: &[usize], u: usize, k: &Dom) -> Dmp {
    if u == 0 {
        return Dmp::L(dup_inflate(f.leaf(), m[0], k));
    }
    if m.iter().all(|&x| x == 1) {
        return f.clone();
    }
    rec_inflate(f, m, u, 0, k)
}

/// `dmp_exclude(f, u, K)`: drop the variables `f` doesn't depend on.
pub fn dmp_exclude(f: &Dmp, u: usize, k: &Dom) -> (Vec<usize>, Dmp, usize) {
    if u == 0 || dmp_ground_p(f, None, u) {
        return (vec![], f.clone(), u);
    }
    let terms = dmp_to_dict(f, u);
    let j: Vec<usize> = (0..=u)
        .filter(|&jj| terms.iter().all(|(m, _)| m[jj] == 0))
        .collect();
    if j.is_empty() {
        return (vec![], f.clone(), u);
    }
    let h: Vec<(Monom, Coef)> = terms
        .into_iter()
        .map(|(mut m, c)| {
            for &jj in j.iter().rev() {
                m.remove(jj);
            }
            (m, c)
        })
        .collect();
    let nu = u - j.len();
    (j, dmp_from_dict(&h, nu, k), nu)
}

/// `dmp_include(f, J, u, K)`: the inverse of `dmp_exclude`.
pub fn dmp_include(f: &Dmp, j: &[usize], u: usize, k: &Dom) -> Dmp {
    if j.is_empty() {
        return f.clone();
    }
    let h: Vec<(Monom, Coef)> = dmp_to_dict(f, u)
        .into_iter()
        .map(|(mut m, c)| {
            for &jj in j {
                m.insert(jj, 0);
            }
            (m, c)
        })
        .collect();
    dmp_from_dict(&h, u + j.len(), k)
}

/// `dup_terms_gcd(f, K)`: `(i, f / x**i)` for the largest `i`.
pub fn dup_terms_gcd(f: &[Coef], k: &Dom) -> (usize, Vec<Coef>) {
    if !dup_tc(f, k).is_zero() || f.is_empty() {
        return (0, f.to_vec());
    }
    let i = f.iter().rev().take_while(|c| c.is_zero()).count();
    (i, f[..f.len() - i].to_vec())
}

/// `dmp_terms_gcd(f, u, K)`.
pub fn dmp_terms_gcd(f: &Dmp, u: usize, k: &Dom) -> (Monom, Dmp) {
    if !dmp_ground_tc(f, u, k).is_zero() || dmp_zero_p(f, u) {
        return (vec![0; u + 1], f.clone());
    }
    let terms = dmp_to_dict(f, u);
    let mut g = terms[0].0.clone();
    for (m, _) in &terms[1..] {
        for (a, b) in g.iter_mut().zip(m) {
            *a = (*a).min(*b);
        }
    }
    if g.iter().all(|&x| x == 0) {
        return (g, f.clone());
    }
    let h: Vec<(Monom, Coef)> = terms
        .into_iter()
        .map(|(m, c)| (m.iter().zip(&g).map(|(a, b)| a - b).collect(), c))
        .collect();
    (g, dmp_from_dict(&h, u, k))
}

fn rec_list_terms(g: &Dmp, v: usize, monom: &mut Monom, out: &mut Vec<(Monom, Coef)>) {
    let d = dmp_degree(g, v);
    match g {
        Dmp::L(cs) => {
            for (i, c) in cs.iter().enumerate() {
                if c.is_zero() {
                    continue;
                }
                let mut m = monom.clone();
                m.push((d - i as i64) as usize);
                out.push((m, c.clone()));
            }
        }
        Dmp::N(cs) => {
            for (i, c) in cs.iter().enumerate() {
                monom.push((d - i as i64) as usize);
                rec_list_terms(c, v - 1, monom, out);
                monom.pop();
            }
        }
    }
}

/// `dmp_list_terms(f, u, K)`: the terms in decreasing (lex) order.
pub fn dmp_list_terms(f: &Dmp, u: usize, k: &Dom) -> Vec<(Monom, Coef)> {
    let mut terms = Vec::new();
    rec_list_terms(f, u, &mut Vec::new(), &mut terms);
    if terms.is_empty() {
        return vec![(vec![0; u + 1], k.zero())];
    }
    terms
}

/// `dup_slice(f, m, n, K)`: the terms of degree `m <= d < n`.
pub fn dup_slice(f: &[Coef], m: usize, n: usize, k: &Dom) -> Vec<Coef> {
    let len = f.len();
    let mm = len.saturating_sub(m);
    let nn = len.saturating_sub(n);
    let mut g: Vec<Coef> = if nn < mm { f[nn..mm].to_vec() } else { vec![] };
    let lead = g.iter().take_while(|c| c.is_zero()).count();
    g.drain(..lead);
    if g.is_empty() {
        return vec![];
    }
    g.extend(std::iter::repeat_n(k.zero(), m));
    g
}

/// `dmp_slice_in(f, m, n, j, u, K)`.
pub fn dmp_slice_in(f: &Dmp, m: usize, n: usize, j: usize, u: usize, k: &Dom) -> Dmp {
    assert!(j <= u, "-{u} <= j < {u} expected, got {j}");
    if u == 0 {
        return Dmp::L(dup_slice(f.leaf(), m, n, k));
    }
    let mut g: Vec<(Monom, Coef)> = Vec::new();
    for (mut monom, coeff) in dmp_to_dict(f, u) {
        let e = monom[j];
        if e < m || e >= n {
            monom[j] = 0;
        }
        match g.iter_mut().find(|(mm, _)| *mm == monom) {
            Some((_, c)) => *c = k.add(c, &coeff),
            None => g.push((monom, coeff)),
        }
    }
    dmp_from_dict(&g, u, k)
}

/// `dmp_slice(f, m, n, u, K)`.
pub fn dmp_slice(f: &Dmp, m: usize, n: usize, u: usize, k: &Dom) -> Dmp {
    dmp_slice_in(f, m, n, 0, u, k)
}

/// `dup_apply_pairs` / `dmp_apply_pairs`: `h` applied to aligned
/// coefficient pairs.
pub fn dmp_apply_pairs(
    f: &Dmp,
    g: &Dmp,
    h: &dyn Fn(&Coef, &Coef) -> Coef,
    u: usize,
    k: &Dom,
) -> Dmp {
    if u == 0 {
        let (a, b) = (f.leaf(), g.leaf());
        let n = a.len().max(b.len());
        let pad = |v: &[Coef]| -> Vec<Coef> {
            let mut out = vec![k.zero(); n - v.len()];
            out.extend_from_slice(v);
            out
        };
        let (a, b) = (pad(a), pad(b));
        return Dmp::L(dup_strip(a.iter().zip(&b).map(|(x, y)| h(x, y)).collect()));
    }
    let (a, b) = (f.node(), g.node());
    let n = a.len().max(b.len());
    let pad = |v: &[Dmp]| -> Vec<Dmp> {
        let mut out = dmp_zeros(n - v.len(), u - 1);
        out.extend_from_slice(v);
        out
    };
    let (a, b) = (pad(a), pad(b));
    dmp_strip(
        Dmp::N(
            a.iter()
                .zip(&b)
                .map(|(x, y)| dmp_apply_pairs(x, y, h, u - 1, k))
                .collect(),
        ),
        u,
    )
}

/// `dmp_inject(f, u, K, front)`: move the generators of the polynomial
/// ring `K` into `f`, giving a polynomial over `K.dom` at level `w`.
pub fn dmp_inject(f: &Dmp, u: usize, k: &Dom, front: bool) -> (Dmp, usize) {
    let Dom::Poly(r) = k else {
        panic!("dmp_inject needs a polynomial ring")
    };
    let mut h: Vec<(Monom, Coef)> = vec![];
    for (fm, g) in dmp_to_dict(f, u) {
        for (gm, c) in &g.as_poly().terms {
            let m = if front {
                gm.iter().chain(&fm).copied().collect()
            } else {
                fm.iter().chain(gm).copied().collect()
            };
            h.push((m, c.clone()));
        }
    }
    let w = u + r.ngens();
    (dmp_from_dict(&h, w, &r.dom), w)
}

/// The largest degree [`dmp_inject`] gives an injected generator: the
/// result is dense, so a domain monomial like `m**(1/q)` to a huge power
/// (a Float exponent made Rational) could not be allocated.
pub const MAX_INJECT_DEGREE: usize = 1 << 24;

/// Whether every domain exponent of `f` is at most [`MAX_INJECT_DEGREE`],
/// so that [`dmp_inject`] can allocate its dense result.
pub fn dmp_inject_fits(f: &Dmp, u: usize, k: &Dom) -> bool {
    let Dom::Poly(_) = k else {
        return true;
    };
    dmp_to_dict(f, u).iter().all(|(_, g)| {
        g.as_poly()
            .terms
            .as_map()
            .keys()
            .all(|m| m.iter().all(|e| *e <= MAX_INJECT_DEGREE))
    })
}

/// `dmp_eject(f, u, K, front)`: the inverse of [`dmp_inject`].
pub fn dmp_eject(f: &Dmp, u: usize, k: &Dom, front: bool) -> Dmp {
    let Dom::Poly(r) = k else {
        panic!("dmp_eject needs a polynomial ring")
    };
    let n = r.ngens();
    let v = u + 1 - n;
    let mut h: Vec<(Monom, Vec<(Monom, Coef)>)> = vec![];
    for (m, c) in dmp_to_dict(f, u) {
        let (gm, fm) = if front {
            (m[..n].to_vec(), m[n..].to_vec())
        } else {
            (m[m.len() - n..].to_vec(), m[..m.len() - n].to_vec())
        };
        match h.iter_mut().find(|(x, _)| *x == fm) {
            Some(slot) => slot.1.push((gm, c)),
            None => h.push((fm, vec![(gm, c)])),
        }
    }
    let terms: Vec<(Monom, Coef)> = h
        .into_iter()
        .map(|(fm, g)| {
            let p = crate::rings::SPoly::from_terms(r, g);
            (fm, Coef::Poly(std::sync::Arc::new(p)))
        })
        .collect();
    dmp_from_dict(&terms, v - 1, k)
}

// -- sorting, as `_sort_factors` ------------------------------------------------------

fn coef_cmp(x: &Coef, y: &Coef) -> Ordering {
    match (x, y) {
        (Coef::Int(a), Coef::Int(b)) => a.cmp(b),
        (Coef::Rat(a), Coef::Rat(b)) => a.cmp(b),
        (Coef::Poly(a), Coef::Poly(b)) => a.cmp_key(b),
        (Coef::Ex(a), Coef::Ex(b)) => {
            if a == b {
                Ordering::Equal
            } else {
                a.0.sort_cmp(&*b.0)
            }
        }
        (Coef::Frac(a), Coef::Frac(b)) => a.cmp_key(b),
        // GaussianElement.__lt__: [y, x] < [y', x']
        (Coef::GInt(a), Coef::GInt(b)) => (&a.1, &a.0).cmp(&(&b.1, &b.0)),
        (Coef::GRat(a), Coef::GRat(b)) => (&a.1, &a.0).cmp(&(&b.1, &b.0)),
        (Coef::Real(a, _), Coef::Real(b, _)) => crate::floats::r_cmp(a, b),
        (Coef::Mod(a), Coef::Mod(b)) => a.cmp(b),
        // ANP: by the lists of coefficients.
        (Coef::Alg(a), Coef::Alg(b)) => a.cmp(b),
        _ => panic!("mixed domain elements"),
    }
}

/// Python's comparison of nested lists.
pub fn cmp_dmp(a: &Dmp, b: &Dmp) -> Ordering {
    match (a, b) {
        (Dmp::L(x), Dmp::L(y)) => {
            for (p, q) in x.iter().zip(y) {
                let o = coef_cmp(p, q);
                if o != Ordering::Equal {
                    return o;
                }
            }
            x.len().cmp(&y.len())
        }
        (Dmp::N(x), Dmp::N(y)) => {
            for (p, q) in x.iter().zip(y) {
                let o = cmp_dmp(p, q);
                if o != Ordering::Equal {
                    return o;
                }
            }
            x.len().cmp(&y.len())
        }
        _ => panic!("comparing polynomials of different levels"),
    }
}
