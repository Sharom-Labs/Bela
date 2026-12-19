//! Logarithms, exponentials and inverse trigonometric and hyperbolic
//! functions of power series.
#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::Arc;

use bela_polys::domain::{Dom, PResult, PolyError};
use bela_polys::puiseux::Q;
use bela_polys::rings::{PolyRing, SPoly};

use super::basic::{
    div_int, get_constant_term, giant_steps, has_constant_term, int, range_len, rs_diff,
    rs_integrate, rs_is_puiseux, rs_mul, rs_pow, rs_puiseux, rs_series_from_list, rs_square,
};
use super::constants::{GroundFn, const_or_domain_error, consts};
use super::inverse::{rs_nth_root, rs_series_inversion, series_inversion1};
use super::series::Series;
use crate::Func;
use crate::bridge::expr_gen;

/// A series function `f(p, x_i, prec)` of polynomials.
pub type SeriesFn = fn(&SPoly, usize, Q) -> PResult<SPoly>;

fn one_q() -> Q {
    Q::from_integer(1)
}

/// `rs_log(p, x, prec)`.
pub fn rs_log<S: Series>(p: &S, i: usize, prec: Q) -> PResult<S> {
    if rs_is_puiseux(p, i)? {
        return rs_puiseux(rs_log, p, i, prec);
    }
    if p.is_one() {
        return Ok(p.zero());
    }
    let c = get_constant_term(p, i)?;
    if c.is_zero() {
        return Err(PolyError::NotImplemented(String::new()));
    }
    let (p, _, v) = consts(p, &c, &[GroundFn::Func(Func::Log)])?;
    let dlog = p.diff_in(i)?;
    let dlog = rs_mul(&dlog, &series_inversion1(&p, i, prec)?, i, prec - one_q())?;
    Ok(rs_integrate(&dlog, i)?.add(&v[0]))
}

/// `rs_LambertW(p, x, prec)`.
pub fn rs_lambert_w<S: Series>(p: &S, i: usize, prec: Q) -> PResult<S> {
    if rs_is_puiseux(p, i)? {
        return rs_puiseux(rs_lambert_w, p, i, prec);
    }
    if has_constant_term(p, i)? {
        return Err(PolyError::NotImplemented(
            "Polynomial must not have constant term in the series variables".into(),
        ));
    }
    let mut p1 = p.zero();
    for precx in giant_steps(prec) {
        let e = rs_exp(&p1, i, precx)?;
        let p2 = rs_mul(&e, &p1, i, precx)?.sub(p);
        let p3 = rs_mul(&e, &p1.add(&p.one()), i, precx)?;
        let p3 = rs_series_inversion(&p3, i, precx)?;
        p1 = p1.sub(&rs_mul(&p2, &p3, i, precx)?);
    }
    Ok(p1)
}

/// `_exp1(p, x, prec)`: Newton's iteration on the logarithm.
fn exp1<S: Series>(p: &S, i: usize, prec: Q) -> PResult<S> {
    let mut p1 = p.one();
    for precx in giant_steps(prec) {
        let pt = p.sub(&rs_log(&p1, i, precx)?);
        p1 = p1.add(&rs_mul(&pt, &p1, i, precx)?);
    }
    Ok(p1)
}

/// `rs_exp(p, x, prec)`.
pub fn rs_exp<S: Series>(p: &S, i: usize, prec: Q) -> PResult<S> {
    if rs_is_puiseux(p, i)? {
        return rs_puiseux(rs_exp, p, i, prec);
    }
    let c = get_constant_term(p, i)?;
    if !c.is_zero() {
        let (p, c, v) = consts(p, &c, &[GroundFn::Func(Func::Exp)])?;
        let p1 = p.sub(&c);
        return Ok(v[0].mul(&rs_exp(&p1, i, prec)?));
    }
    if p.len() > 20 {
        return exp1(p, i, prec);
    }
    let one = p.one();
    let mut n = num_bigint::BigInt::from(1);
    let mut coeffs = vec![];
    for k in 0..range_len(prec)? {
        coeffs.push(div_int(&one, n.clone())?);
        n *= k + 1;
    }
    rs_series_from_list(p, &coeffs, i, prec, true)
}

/// `_atan(p, x, prec)`: the series of `atan` for small univariate series.
pub fn atan_small<S: Series>(p: &S, i: usize, prec: Q) -> PResult<S> {
    let mo = int(p, -1);
    let mut c = vec![mo.neg()];
    let p2 = rs_square(p, i, prec)?;
    for k in 1..range_len(prec)? {
        c.push(div_int(&mo.pow(k as usize), 2 * k + 1)?);
    }
    let s = rs_series_from_list(&p2, &c, i, prec, true)?;
    rs_mul(&s, p, i, prec)
}

/// `rs_atan(p, x, prec)`.
pub fn rs_atan<S: Series>(p: &S, i: usize, prec: Q) -> PResult<S> {
    if rs_is_puiseux(p, i)? {
        return rs_puiseux(rs_atan, p, i, prec);
    }
    let c = get_constant_term(p, i)?;
    let (p, konst) = if !c.is_zero() {
        let (p, _, v) = consts(p, &c, &[GroundFn::Func(Func::Atan)])?;
        (p, v[0].clone())
    } else {
        (p.clone(), p.zero())
    };
    let dp = p.diff_in(i)?;
    let p1 = rs_square(&p, i, prec)?.add(&p.one());
    let p1 = rs_series_inversion(&p1, i, prec - one_q())?;
    let p1 = rs_mul(&dp, &p1, i, prec - one_q())?;
    Ok(rs_integrate(&p1, i)?.add(&konst))
}

/// `rs_asin(p, x, prec)`.
pub fn rs_asin<S: Series>(p: &S, i: usize, prec: Q) -> PResult<S> {
    if rs_is_puiseux(p, i)? {
        return rs_puiseux(rs_asin, p, i, prec);
    }
    if has_constant_term(p, i)? {
        return Err(PolyError::NotImplemented(
            "Polynomial must not have constant term in series variables".into(),
        ));
    }
    if p.len() > 20 {
        let dp = rs_diff(p, i)?;
        let p1 = p.one().sub(&rs_square(p, i, prec - one_q())?);
        let p1 = rs_nth_root(&p1, -2, i, prec - one_q())?;
        let p1 = rs_mul(&dp, &p1, i, prec - one_q())?;
        return rs_integrate(&p1, i);
    }
    let mut c = vec![p.zero(), p.one(), p.zero()];
    let mut k = 3;
    let n = range_len(prec)?;
    while k < n {
        let prev = c[c.len() - 2].clone();
        let num = prev.mul_ground(&p.dom().from_int((k - 2) * (k - 2)));
        c.push(div_int(&num, k * (k - 1))?);
        c.push(p.zero());
        k += 2;
    }
    rs_series_from_list(p, &c, i, prec, true)
}

/// `_atanh(p, x, prec)`.
pub fn atanh_small<S: Series>(p: &S, i: usize, prec: Q) -> PResult<S> {
    let one = p.one();
    let mut c = vec![one.clone()];
    let p2 = rs_square(p, i, prec)?;
    for k in 1..range_len(prec)? {
        c.push(div_int(&one, 2 * k + 1)?);
    }
    let s = rs_series_from_list(&p2, &c, i, prec, true)?;
    rs_mul(&s, p, i, prec)
}

/// `rs_atanh(p, x, prec)`.
pub fn rs_atanh<S: Series>(p: &S, i: usize, prec: Q) -> PResult<S> {
    if rs_is_puiseux(p, i)? {
        return rs_puiseux(rs_atanh, p, i, prec);
    }
    let c = get_constant_term(p, i)?;
    let konst = if !c.is_zero() {
        const_or_domain_error(&c, GroundFn::Func(Func::Atanh))?
    } else {
        p.zero()
    };
    let dp = rs_diff(p, i)?;
    let p1 = rs_square(p, i, prec)?.neg().add(&p.one());
    let p1 = rs_series_inversion(&p1, i, prec - one_q())?;
    let p1 = rs_mul(&dp, &p1, i, prec - one_q())?;
    Ok(rs_integrate(&p1, i)?.add(&konst))
}

/// `rs_asinh(p, x, prec)`.
pub fn rs_asinh<S: Series>(p: &S, i: usize, prec: Q) -> PResult<S> {
    if rs_is_puiseux(p, i)? {
        return rs_puiseux(rs_asinh, p, i, prec);
    }
    let c = get_constant_term(p, i)?;
    let konst = if !c.is_zero() {
        const_or_domain_error(&c, GroundFn::Func(Func::Asinh))?
    } else {
        p.zero()
    };
    let dp = rs_diff(p, i)?;
    let denom = rs_square(p, i, prec)?.add(&p.one());
    let p1 = rs_nth_root(&denom, -2, i, prec - one_q())?;
    let p1 = rs_mul(&dp, &p1, i, prec - one_q())?;
    Ok(rs_integrate(&p1, i)?.add(&konst))
}

/// `rs_fun(p, f, x, prec)`: `f` of a series through the series of `f` in
/// a fresh variable (`ring('_x', R.domain)`).
pub fn rs_fun<S: Series>(p: &S, f: SeriesFn, i: usize, prec: Q) -> PResult<S> {
    let c = crate::Context::global();
    let r1: Arc<PolyRing> = PolyRing::new(vec![expr_gen(&c.symbol("_x"))], p.dom().clone());
    let x = SPoly::generator(&r1, 0);
    let h = prec.to_integer();
    let (x1, p1) = match p.zm_coeff() {
        Some(c0) => (x.add(&SPoly::ground(&r1, c0.clone())), p.sub(&p.ground(c0))),
        None => (x.clone(), p.clone()),
    };
    let q = f(&x1, 0, Q::from_integer(h))?;
    let mut coeffs = vec![p.zero(); h.max(0) as usize];
    for (m, v) in &q.terms {
        if m[0] >= coeffs.len() {
            return Err(PolyError::Other(
                "IndexError: list assignment index out of range".into(),
            ));
        }
        coeffs[m[0]] = p.ground(v.clone());
    }
    // SymPy's finite-field scalar * R(1) stays a scalar. Its final
    // concurrent block must gain a nonconstant term before rs_mul.
    if let Dom::FF(field) = p.dom()
        && !coeffs.is_empty()
    {
        let j = (coeffs.len() as f64).sqrt() as usize + 1;
        let r = (coeffs.len() - 1) / j * j;
        if q.terms.contains_key(&vec![r]) {
            let mut scalar = true;
            for (n, coefficient) in coeffs.iter().enumerate().skip(r + 1) {
                if !coefficient.is_zero() {
                    let t = rs_pow(&p1, (n - r) as i64, i, prec)?;
                    if t.qterms()?
                        .iter()
                        .any(|(m, _)| m.iter().any(|e| *e != Q::from_integer(0)))
                    {
                        scalar = false;
                        break;
                    }
                }
            }
            if scalar {
                return Err(PolyError::Other(format!(
                    "AttributeError: 'SymmetricModularIntegerMod{}' object has no attribute 'ring'",
                    field.p
                )));
            }
        }
    }
    rs_series_from_list(&p1, &coeffs, i, prec, true)
}

/// `rs_newton(p, x, prec)`: the power sums of the roots of `p`.
pub fn rs_newton(p: &SPoly, i: usize, prec: Q) -> PResult<SPoly> {
    let deg = p.degree_in(0).unwrap_or(0) as i64;
    let p1 = super::basic::invert_monoms(p);
    let p2 = rs_series_inversion(&p1, i, prec)?;
    let p3 = rs_mul(&p1.diff_in(i), &p2, i, prec)?;
    Ok(int(p, deg).sub(&p3.mul(&SPoly::generator(&p.ring, i))))
}

/// `rs_compose_add(p1, p2)`: the polynomial of the sums of the roots.
pub fn rs_compose_add(p1: &SPoly, p2: &SPoly) -> PResult<SPoly> {
    use super::basic::{invert_monoms, rs_hadamard_exp};
    let ring = &p1.ring;
    let d = |p: &SPoly| p.degree_in(0).unwrap_or(0) as i64;
    let prec = Q::from_integer(d(p1) * d(p2) + 1);
    let np1e = rs_hadamard_exp(&rs_newton(p1, 0, prec)?, false)?;
    let np2e = rs_hadamard_exp(&rs_newton(p2, 0, prec)?, false)?;
    let np3e = rs_mul(&np1e, &np2e, 0, prec)?;
    let np3 = rs_hadamard_exp(&np3e, true)?;
    let c0 = np3.coeff_of(&[0]);
    let np3a = SPoly::ground(ring, c0).sub(&np3);
    let np3a = np3a.exquo(&SPoly::generator(ring, 0))?;
    let q = rs_integrate(&np3a, 0)?;
    let q = rs_exp(&q, 0, prec)?;
    let q = invert_monoms(&q);
    let q = q.primitive()?.1;
    let dp = d(p1) * d(p2) - d(&q);
    Ok(if dp != 0 {
        q.mul(&SPoly::generator(ring, 0).pow(dp as usize))
    } else {
        q
    })
}
