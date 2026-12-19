//! Inverses of power series: `1/p` (Newton's iteration), the series
//! reversion, and `p**(1/n)`.
#[allow(unused_imports)]
use crate::prelude::*;

use num_traits::Zero as _;
use bela_polys::domain::{Coef, Dom, PResult, PolyError};
use bela_polys::puiseux::Q;
use bela_polys::rings::SPoly;

use super::basic::{
    coefficient_t, div_int, giant_steps, has_constant_term, min_power, mul_xin, rs_is_puiseux,
    rs_mul, rs_pow, rs_puiseux, rs_subs, rs_trunc,
};
use super::constants::{GroundFn, const_of};
use super::series::Series;

/// `K.is_unit(c)`.
fn is_unit(k: &Dom, c: &Coef) -> bool {
    match (k, c) {
        (Dom::ZZ, Coef::Int(n)) => n.magnitude() == &num_bigint::BigUint::from(1u32),
        (Dom::Poly(r), Coef::Poly(p)) => p.is_ground() && is_unit(&r.dom, &p.constant()),
        (Dom::ZZ_I, _) => {
            k.is_one(c) || k.is_one(&k.neg(c)) || {
                let i = Coef::GInt(Box::new((0.into(), 1.into())));
                *c == i || k.neg(c) == i
            }
        }
        _ if k.is_field() => !c.is_zero(),
        _ => false,
    }
}

/// `_series_inversion1(p, x, prec)`: `1/p` for `p` with an invertible
/// constant term.
pub fn series_inversion1<S: Series>(p: &S, i: usize, prec: Q) -> PResult<S> {
    if rs_is_puiseux(p, i)? {
        return rs_puiseux(series_inversion1, p, i, prec);
    }
    let Some(c) = p.zm_coeff() else {
        return Err(PolyError::Value("No constant term in series".into()));
    };
    let rest = p.sub(&p.ground(c.clone()));
    if has_constant_term(&rest, i)? {
        return Err(PolyError::Value(
            "p cannot contain a constant term depending on parameters".into(),
        ));
    }
    let k = p.dom();
    if !is_unit(k, &c) {
        return Err(PolyError::Value(format!(
            "Constant term {c} must be a unit in {}",
            k.name()
        )));
    }
    let mut p1 = if k.is_one(&c) {
        p.one()
    } else {
        p.one().quo_ground(&c)?
    };
    for precx in giant_steps(prec) {
        let t = p.one().sub(&rs_mul(&p1, p, i, precx)?);
        p1 = p1.add(&rs_mul(&p1, &t, i, precx)?);
    }
    Ok(p1)
}

/// `rs_series_inversion(p, x, prec)`.
pub fn rs_series_inversion<S: Series>(p: &S, i: usize, prec: Q) -> PResult<S> {
    if p.is_zero() {
        return Err(PolyError::ZeroDivision);
    }
    let m = min_power(p, i)?;
    let (p, prec) = if !m.is_zero() {
        (mul_xin(p, i, -m)?, prec + m)
    } else {
        (p.clone(), prec)
    };
    let Some(c) = p.zm_coeff() else {
        return Err(PolyError::NotImplemented(
            "No constant term in series".into(),
        ));
    };
    if has_constant_term(&p.sub(&p.ground(c)), i)? {
        return Err(PolyError::NotImplemented(
            "p - p[0] must not have a constant term in the series variables".into(),
        ));
    }
    let r = series_inversion1(&p, i, prec)?;
    if m.is_zero() {
        Ok(r)
    } else {
        mul_xin(&r, i, -m)
    }
}

/// `rs_series_reversion(p, x, n, y)`: the series `r` in `y` with
/// `p(r) = y`.
pub fn rs_series_reversion(p: &SPoly, i: usize, n: i64, j: usize) -> PResult<SPoly> {
    let ring = &p.ring;
    if has_constant_term(p, i)? {
        return Err(PolyError::Value(
            "p must not contain a constant term in the series variable".into(),
        ));
    }
    let a = coefficient_t(p, i, 1);
    let zm = ring.zero_monom();
    let a = match a.terms.get(&zm) {
        Some(c) if a.terms.len() == 1 => c.clone(),
        _ => {
            return Err(PolyError::Value(
                "the linear coefficient must be a constant".into(),
            ));
        }
    };
    let y = SPoly::generator(ring, j);
    let mut r = y.quo_ground(&a)?;
    for k in 2..n {
        let sp = rs_subs(p, &[(i, r.clone())], j, Q::from_integer(k + 1))?;
        let sp = coefficient_t(&sp, j, k as usize).mul(&y.pow(k as usize));
        r = r.sub(&sp.quo_ground(&a)?);
    }
    Ok(r)
}

/// `_nth_root1(p, n, x, prec)` for `p` with constant term 1.
fn nth_root1<S: Series>(p: &S, n: i64, i: usize, prec: Q) -> PResult<S> {
    if rs_is_puiseux(p, i)? {
        return rs_puiseux(|p, i, prec| nth_root1(p, n, i, prec), p, i, prec);
    }
    if p.zm_coeff().is_none() {
        return Err(PolyError::NotImplemented(
            "No constant term in series".into(),
        ));
    }
    if p.is_one() || n == 1 {
        return Ok(p.clone());
    }
    if n == 0 {
        return Ok(p.one());
    }
    let (n, sign) = if n < 0 { (-n, true) } else { (n, false) };
    let mut p1 = p.one();
    for precx in giant_steps(prec) {
        let tmp = rs_pow(&p1, n + 1, i, precx)?;
        let tmp = rs_mul(&tmp, p, i, precx)?;
        p1 = p1.add(&div_int(&p1, n)?).sub(&div_int(&tmp, n)?);
    }
    if sign {
        Ok(p1)
    } else if n == 2 && *p.dom() != Dom::ZZ {
        // Newton iterates approximate the inverse square root. Multiply
        // directly at the requested order; inverting an underdetermined
        // low-order iterate can reintroduce terms beyond the cutoff.
        rs_mul(&p1, p, i, prec)
    } else {
        series_inversion1(&p1, i, prec)
    }
}

/// `rs_nth_root(p, n, x, prec)`: `p**(1/n)`.
pub fn rs_nth_root<S: Series>(p: &S, n: i64, i: usize, prec: Q) -> PResult<S> {
    if n == 0 {
        if p.is_zero() {
            return Err(PolyError::Value("0**0 expression".into()));
        }
        return Ok(p.one());
    }
    if n == 1 {
        return rs_trunc(p, i, prec);
    }
    let m = min_power(p, i)?;
    let shift = m / n;
    let p = mul_xin(p, i, -m)?;
    let prec = prec - shift;
    let res = if has_constant_term(&p.sub(&p.one()), i)? {
        let c0 = p.zm_coeff().unwrap_or_else(|| p.dom().zero());
        let root = const_of(&p.ground(c0.clone()), &GroundFn::Root(n)).map_err(|_| {
            PolyError::Domain("The given series cannot be expanded in this domain.".into())
        })?;
        let q = p.quo_ground(&c0)?;
        rs_nth_root(&q, n, i, prec)?.mul(&root)
    } else {
        nth_root1(&p, n, i, prec)?
    };
    if m.is_zero() {
        Ok(res)
    } else {
        mul_xin(&res, i, shift)
    }
}
