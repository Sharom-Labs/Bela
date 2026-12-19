//! Truncated arithmetic of power series, in one series variable `x_i` and
//! to a precision `prec` (the terms of degree `>= prec` in `x_i` are
//! dropped), and the Puiseux helpers (`rs_is_puiseux`, `rs_puiseux`).
#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::HashMap;

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_traits::{One, Signed as _, Zero as _};
use bela_polys::domain::{Coef, Dom, PResult, PolyError};
use bela_polys::puiseux::{Q, QMonom, q_coef};
use bela_polys::rings::{Monom, SPoly};

use super::series::Series;

/// `R(n)` as a ground element of `p`'s ring.
pub fn int<S: Series>(p: &S, n: i64) -> S {
    p.int(n)
}

/// `p / n` for an integer `n` (`quo_ground`).
pub fn div_int<S: Series>(p: &S, n: impl Into<BigInt>) -> PResult<S> {
    p.quo_ground(&p.dom().from_int(n.into()))
}

/// The name of the generator `x_i` (for messages).
pub fn gen_name<S: Series>(p: &S, i: usize) -> String {
    p.ring().symbols[i].0.name()
}

/// `rs_trunc(p, x, prec)`.
pub fn rs_trunc<S: Series>(p: &S, i: usize, prec: Q) -> PResult<S> {
    p.trunc(i, prec)
}

/// `rs_is_puiseux(p, x)`: a fractional power of `x_i` (a negative one is
/// SymPy's `ValueError`).
pub fn rs_is_puiseux<S: Series>(p: &S, i: usize) -> PResult<bool> {
    for (k, _) in p.qterms()? {
        if !k[i].is_integer() {
            return Ok(true);
        }
        if k[i].is_negative() {
            return Err(PolyError::Value(format!(
                "The series is not regular in {}",
                gen_name(p, i)
            )));
        }
    }
    Ok(false)
}

/// The least common denominator of the powers of `x_i`.
fn puiseux_den<S: Series>(p: &S, i: usize) -> PResult<i64> {
    Ok(p.qterms()?
        .iter()
        .fold(1i64, |n, (k, _)| n.lcm(k[i].denom())))
}

/// `rs_puiseux(f, p, x, prec)`: `f` of the series in `x_i**(1/n)`.
pub fn rs_puiseux<S: Series>(
    f: impl Fn(&S, usize, Q) -> PResult<S>,
    p: &S,
    i: usize,
    prec: Q,
) -> PResult<S> {
    let n = puiseux_den(p, i)?;
    if n == 1 {
        return f(p, i, prec);
    }
    let p1 = pow_xin(p, i, Q::from_integer(n))?;
    let r = f(&p1, i, prec * n)?;
    pow_xin(&r, i, Q::new(1, n))
}

/// [`rs_puiseux`] for a function giving two series.
pub fn rs_puiseux_pair<S: Series>(
    f: impl Fn(&S, usize, Q) -> PResult<(S, S)>,
    p: &S,
    i: usize,
    prec: Q,
) -> PResult<(S, S)> {
    let n = puiseux_den(p, i)?;
    if n == 1 {
        return f(p, i, prec);
    }
    let p1 = pow_xin(p, i, Q::from_integer(n))?;
    let (a, b) = f(&p1, i, prec * n)?;
    let n1 = Q::new(1, n);
    Ok((pow_xin(&a, i, n1)?, pow_xin(&b, i, n1)?))
}

/// `pow_xin(p, i, n)`: `x_i -> x_i**n`.
pub fn pow_xin<S: Series>(p: &S, i: usize, n: Q) -> PResult<S> {
    p.from_qterms(
        p.qterms()?
            .into_iter()
            .map(|(mut k, v)| {
                let exponent = k.get_mut(i).ok_or_else(|| {
                    PolyError::Other("IndexError: list index out of range".into())
                })?;
                *exponent *= n;
                Ok((k, v))
            })
            .collect::<PResult<_>>()?,
    )
}

/// `mul_xin(p, i, n)`: `p*x_i**n` (`n` may be negative).
pub fn mul_xin<S: Series>(p: &S, i: usize, n: Q) -> PResult<S> {
    p.from_qterms(
        p.qterms()?
            .into_iter()
            .map(|(mut k, v)| {
                let exponent = k.get_mut(i).ok_or_else(|| {
                    PolyError::Other("IndexError: list index out of range".into())
                })?;
                *exponent += n;
                Ok((k, v))
            })
            .collect::<PResult<_>>()?,
    )
}

/// `min(p, key=lambda k: k[i])[i]`: the lowest power of `x_i`.
pub fn min_power<S: Series>(p: &S, i: usize) -> PResult<Q> {
    p.qterms()?
        .iter()
        .map(|(k, _)| k[i])
        .min()
        .ok_or_else(|| PolyError::Value("min() iterable argument is empty".into()))
}

fn monomial_mul(a: &[Q], b: &[Q]) -> QMonom {
    a.iter().zip(b).map(|(x, y)| x + y).collect()
}

/// A dict of terms, as SymPy's functions build them (`p[exp] =
/// get(exp, 0) + v`).
struct Acc {
    keys: Vec<QMonom>,
    vals: HashMap<QMonom, Coef>,
}

impl Acc {
    fn new() -> Acc {
        Acc {
            keys: vec![],
            vals: HashMap::new(),
        }
    }
    fn add(&mut self, k: &Dom, m: QMonom, v: Coef) {
        match self.vals.get_mut(&m) {
            Some(c) => *c = k.add(c, &v),
            None => {
                self.keys.push(m.clone());
                self.vals.insert(m, v);
            }
        }
    }
    fn into_terms(mut self) -> Vec<(QMonom, Coef)> {
        self.keys
            .into_iter()
            .map(|m| {
                let v = self.vals.remove(&m).unwrap();
                (m, v)
            })
            .collect()
    }
}

/// `rs_mul(p1, p2, x, prec)`.
pub fn rs_mul<S: Series>(p1: &S, p2: &S, i: usize, prec: Q) -> PResult<S> {
    if p1.ring() != p2.ring() {
        return Err(PolyError::Value("p1 and p2 must have the same ring".into()));
    }
    if let Some(r) = p1.mul_trunc_fast(p2, i, prec) {
        return Ok(r);
    }
    let k = p1.dom();
    let mut items2 = p2.qterms()?;
    items2.sort_by(|a, b| a.0[i].cmp(&b.0[i]));
    let mut acc = Acc::new();
    for (e1, v1) in p1.qterms()? {
        for (e2, v2) in &items2 {
            if e1[i] + e2[i] < prec {
                acc.add(k, monomial_mul(&e1, e2), k.mul(&v1, v2));
            } else {
                break;
            }
        }
    }
    p1.from_qterms(acc.into_terms())
}

/// `rs_square(p, x, prec)`.
pub fn rs_square<S: Series>(p: &S, i: usize, prec: Q) -> PResult<S> {
    if let Some(r) = p.square_trunc_fast(i, prec) {
        return Ok(r);
    }
    let k = p.dom();
    let mut items = p.qterms()?;
    items.sort_by(|a, b| a.0[i].cmp(&b.0[i]));
    let mut acc = Acc::new();
    for a in 0..items.len() {
        let (e1, v1) = &items[a];
        for (e2, v2) in &items[..a] {
            if e1[i] + e2[i] < prec {
                acc.add(k, monomial_mul(e1, e2), k.mul(v1, v2));
            } else {
                break;
            }
        }
    }
    let two = k.from_int(2);
    let mut acc2 = Acc::new();
    for (m, v) in acc.into_terms() {
        acc2.add(k, m, k.mul(&two, &v));
    }
    for (e, v) in p.qterms()? {
        if e[i] * 2 < prec {
            acc2.add(k, monomial_mul(&e, &e), k.mul(&v, &v));
        }
    }
    p.from_qterms(acc2.into_terms())
}

/// `rs_pow(p, n, x, prec)` for an integer `n`.
pub fn rs_pow<S: Series>(p: &S, n: i64, i: usize, prec: Q) -> PResult<S> {
    if n == 0 {
        if p.is_zero() {
            return Err(PolyError::Value("0**0 is undefined".into()));
        }
        return Ok(p.one());
    }
    if p.is_zero() {
        return if n > 0 {
            Ok(p.zero())
        } else {
            Err(PolyError::ZeroDivision)
        };
    }
    let valuation = min_power(p, i)?;
    let shift = valuation * n;
    let prec = prec - shift;
    if prec <= Q::zero() {
        return Ok(p.zero());
    }
    let unit = if valuation.is_zero() {
        p.clone()
    } else {
        mul_xin(p, i, -valuation)?
    };
    let result = rs_trunc(&pow_unit(&unit, n, i, prec)?, i, prec)?;
    if shift.is_zero() {
        Ok(result)
    } else {
        mul_xin(&result, i, shift)
    }
}

/// Integer power of a valuation-zero unit at the adjusted precision.
fn pow_unit<S: Series>(p: &S, n: i64, i: usize, prec: Q) -> PResult<S> {
    if n < 0 {
        let q = rs_pow(p, -n, i, prec)?;
        return super::inverse::rs_series_inversion(&q, i, prec);
    }
    match n {
        1 => return rs_trunc(p, i, prec),
        2 => return rs_square(p, i, prec),
        3 => return rs_mul(p, &rs_square(p, i, prec)?, i, prec),
        _ => {}
    }
    let mut n = n;
    let mut base = p.clone();
    let mut out = p.one();
    loop {
        if n & 1 == 1 {
            out = rs_mul(&base, &out, i, prec)?;
            n -= 1;
            if n == 0 {
                break;
            }
        }
        base = rs_square(&base, i, prec)?;
        n /= 2;
    }
    Ok(out)
}

/// `rs_pow(p, n, x, prec)` for a rational `n`: the `q`-th root to the
/// power `p`.
pub fn rs_pow_rational<S: Series>(p1: &S, n: Q, i: usize, prec: Q) -> PResult<S> {
    let (np, nq) = (*n.numer(), *n.denom());
    if nq == 1 {
        return rs_pow(p1, np, i, prec);
    }
    if p1.is_zero() {
        return if np > 0 {
            Ok(p1.zero())
        } else {
            Err(PolyError::ZeroDivision)
        };
    }
    let valuation = min_power(p1, i)?;
    let shift = valuation * n;
    let prec = prec - shift;
    if prec <= Q::zero() {
        return Ok(p1.zero());
    }
    let unit = if valuation.is_zero() {
        p1.clone()
    } else {
        mul_xin(p1, i, -valuation)?
    };
    let mut res = super::inverse::rs_nth_root(&unit, nq, i, prec)?;
    if np != 1 {
        res = rs_pow(&res, np, i, prec)?;
    }
    let res = rs_trunc(&res, i, prec)?;
    if shift.is_zero() {
        Ok(res)
    } else {
        mul_xin(&res, i, shift)
    }
}

/// `monomial_min(m, x_i) == zero_monom`: free of `x_i` (and no negative
/// powers of the other generators).
fn free_of(m: &[Q], i: usize) -> bool {
    m.iter().enumerate().all(|(j, e)| {
        if j == i {
            e.is_zero()
        } else {
            !e.is_negative()
        }
    })
}

/// `_has_constant_term(p, x)`: a term free of `x`.
pub fn has_constant_term<S: Series>(p: &S, i: usize) -> PResult<bool> {
    Ok(p.qterms()?.iter().any(|(m, _)| free_of(m, i)))
}

/// `_get_constant_term(p, x)`: the terms free of `x`.
pub fn get_constant_term<S: Series>(p: &S, i: usize) -> PResult<S> {
    p.from_qterms(
        p.qterms()?
            .into_iter()
            .filter(|(m, _)| free_of(m, i))
            .collect(),
    )
}

/// `_check_series_var(p, x, name)`: the index and the lowest power of
/// `x_i`, which must not be negative (SymPy's `PoleError`).
pub fn check_series_var<S: Series>(p: &S, i: usize, name: &str) -> PResult<(usize, Q)> {
    let m = min_power(p, i)?;
    if m.is_negative() {
        return Err(PolyError::Other(format!(
            "PoleError: Asymptotic expansion of {name} around [oo] not implemented."
        )));
    }
    Ok((i, m))
}

/// `rs_diff(p, x)`.
pub fn rs_diff<S: Series>(p: &S, i: usize) -> PResult<S> {
    let k = p.dom();
    let mut terms = vec![];
    for (m, c) in p.qterms()? {
        if !m[i].is_zero() {
            let mut e = m.clone();
            e[i] -= Q::one();
            terms.push((e, k.mul(&c, &q_coef(k, m[i])?)));
        }
    }
    p.from_qterms(terms)
}

/// `rs_integrate(p, x)`.
pub fn rs_integrate<S: Series>(p: &S, i: usize) -> PResult<S> {
    let k = p.dom();
    let mut terms = vec![];
    for (m, c) in p.qterms()? {
        let mut e = m.clone();
        e[i] += Q::one();
        let power = m[i] + Q::one();
        if let (Dom::ZZ, Coef::Int(c)) = (k, &c) {
            if power.is_zero() {
                return Err(PolyError::ZeroDivision);
            }
            let q = num_rational::BigRational::new(
                c * num_bigint::BigInt::from(*power.denom()),
                num_bigint::BigInt::from(*power.numer()),
            );
            if q.is_integer() {
                terms.push((e, Coef::Int(q.to_integer())));
                continue;
            }
            if p.rational_exponents() {
                return Err(PolyError::Other(format!(
                    "CoercionFailed: expected an integer, got {q}"
                )));
            }
            let real = Dom::RR(53).convert_from(&Coef::Rat(q), &Dom::QQ)?;
            if let Coef::Real(x, _) = real {
                let text = bela_mp::mpf::to_str(&x, 15, true, None, None, false);
                return Err(PolyError::Other(format!(
                    "CoercionFailed: Cannot convert {text} of type <class 'mpmath.ctx_mp_python.mpf'> from RR to ZZ"
                )));
            }
        }
        let divisor = q_coef(k, power)?;
        terms.push((e, k.quo(&c, &divisor)?));
    }
    p.from_qterms(terms)
}

/// `_invert_monoms(p)`: the coefficients of a univariate `p` reversed.
pub fn invert_monoms(p: &SPoly) -> SPoly {
    let deg = p.degree_in(0).unwrap_or(0);
    SPoly::from_terms(
        &p.ring,
        p.terms.iter().map(|(m, c)| (vec![deg - m[0]], c.clone())),
    )
}

fn factorial(n: usize) -> BigInt {
    (1..=n).fold(BigInt::one(), |a, i| a * i)
}

/// `rs_hadamard_exp(p, inverse)`: each coefficient divided (or
/// multiplied) by the factorial of its degree.
pub fn rs_hadamard_exp(p: &SPoly, inverse: bool) -> PResult<SPoly> {
    let k = &p.ring.dom;
    if *k != Dom::QQ {
        return Err(PolyError::NotImplemented(String::new()));
    }
    let mut terms = vec![];
    for (m, c) in &p.terms {
        let f = k.from_int(factorial(m[0]));
        terms.push((
            m.clone(),
            if inverse { k.mul(c, &f) } else { k.quo(c, &f)? },
        ));
    }
    Ok(SPoly::from_terms(&p.ring, terms))
}

/// `rs_series_from_list(p, c, x, prec, concur)`: `sum(c[i]*p**i)`,
/// truncated (by Paterson and Stockmeyer's baby steps with `concur`).
pub fn rs_series_from_list<S: Series>(
    p: &S,
    c: &[S],
    i: usize,
    prec: Q,
    concur: bool,
) -> PResult<S> {
    let n = c.len();
    if n == 0 {
        // `c[0]` (or `c[-1]` after the baby steps): a precision below one
        // leaves no coefficients.
        return Err(PolyError::Other(
            "IndexError: list index out of range".into(),
        ));
    }
    if !concur {
        let mut q = p.one();
        let mut s = c[0].mul(&q);
        for ci in &c[1..] {
            q = rs_mul(&q, p, i, prec)?;
            s = s.add(&ci.mul(&q));
        }
        return Ok(s);
    }
    let j = ((n as f64).sqrt() + 1.0) as usize;
    let (mut kk, r) = (n / j, n % j);
    if r != 0 {
        kk += 1;
    }
    let mut ax = vec![p.one()];
    let mut q = p.one();
    if p.len() < 20 {
        for _ in 1..j {
            q = rs_mul(&q, p, i, prec)?;
            ax.push(q.clone());
        }
    } else {
        for t in 1..j {
            q = if t % 2 == 0 {
                rs_square(&ax[t / 2], i, prec)?
            } else {
                rs_mul(&q, p, i, prec)?
            };
            ax.push(q.clone());
        }
    }
    let pj = rs_mul(ax.last().unwrap(), p, i, prec)?;
    let mut b = p.one();
    let mut s = p.zero();
    for k in 0..kk - 1 {
        let r = j * k;
        let mut s1 = c[r].clone();
        for t in 1..j {
            s1 = s1.add(&c[r + t].mul(&ax[t]));
        }
        s = s.add(&rs_mul(&s1, &b, i, prec)?);
        b = rs_mul(&b, &pj, i, prec)?;
        if b.is_zero() {
            break;
        }
    }
    let r = j * (kk - 1);
    if r < n {
        let mut s1 = c[r].clone();
        for t in 1..j {
            if r + t >= n {
                break;
            }
            s1 = s1.add(&c[r + t].mul(&ax[t]));
        }
        s = s.add(&rs_mul(&s1, &b, i, prec)?);
    }
    Ok(s)
}

/// `_coefficient_t(p, (i, j))`: the coefficient of `x_i**j`.
pub fn coefficient_t(p: &SPoly, i: usize, j: usize) -> SPoly {
    p.coeff_wrt(i, j)
}

/// `_giant_steps(target)`: mpmath's `giant_steps(2, ceil(target))`,
/// starting at 2.
pub fn giant_steps(target: Q) -> Vec<Q> {
    let mut l = vec![target.ceil().to_integer()];
    while *l.last().unwrap() > 4 {
        let next = l.last().unwrap().div_floor(&2) + 2;
        l.push(next);
    }
    l.reverse();
    if l[0] != 2 {
        l.insert(0, 2);
    }
    l.into_iter().map(Q::from_integer).collect()
}

/// `range(prec)`'s length: `prec` must be an integer.
pub fn range_len(prec: Q) -> PResult<i64> {
    if !prec.is_integer() {
        return Err(PolyError::Type(
            "'PythonMPQ' object cannot be interpreted as an integer".into(),
        ));
    }
    Ok(prec.to_integer())
}

/// `rs_subs(p, {x_j: q, ...}, x, prec)`.
pub fn rs_subs(p: &SPoly, rules: &[(usize, SPoly)], i: usize, prec: Q) -> PResult<SPoly> {
    let ring = &p.ring;
    let n = ring.ngens();
    let mut d: HashMap<(usize, usize), SPoly> = Default::default();
    for v in 0..n {
        d.insert((v, 1), SPoly::generator(ring, v));
    }
    for (v, q) in rules {
        d.insert((*v, 1), q.clone());
    }
    let mut out = SPoly::zero(ring);
    let mut keys: Vec<&Monom> = p.terms.keys().collect();
    keys.sort();
    for m in keys {
        let mut p2 = SPoly::one(ring);
        for v in 0..n {
            let power = m[v];
            if power == 0 {
                continue;
            }
            if !d.contains_key(&(v, power)) {
                let (q, r) = (power / 2, power % 2);
                let val = if r == 0 && d.contains_key(&(v, q)) {
                    rs_square(&d[&(v, q)], i, prec)?
                } else if d.contains_key(&(v, power - 1)) {
                    rs_mul(&d[&(v, power - 1)], &d[&(v, 1)], i, prec)?
                } else {
                    rs_pow(&d[&(v, 1)], power as i64, i, prec)?
                };
                d.insert((v, power), val);
            }
            p2 = rs_mul(&p2, &d[&(v, power)], i, prec)?;
        }
        out = out.add(&p2.mul_ground(&p.terms[m]));
    }
    Ok(out)
}

#[cfg(test)]
#[path = "basic/fuzz_index_tests.rs"]
mod fuzz_index_tests;
