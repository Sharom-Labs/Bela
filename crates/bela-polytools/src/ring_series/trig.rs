//! Trigonometric and hyperbolic functions of power series.
#[allow(unused_imports)]
use crate::prelude::*;

use num_bigint::BigInt;
use bela_polys::domain::PResult;
use bela_polys::puiseux::Q;

use super::basic::{
    check_series_var, div_int, get_constant_term, giant_steps, mul_xin, range_len, rs_is_puiseux,
    rs_mul, rs_puiseux, rs_puiseux_pair, rs_series_from_list, rs_square, rs_trunc,
};
use super::constants::{GroundFn, consts};
use super::elementary::{rs_atan, rs_atanh, rs_exp, rs_fun};
use super::inverse::rs_series_inversion;
use super::series::Series;
use crate::Func;

/// `_tan1(p, x, prec)`: Newton's iteration on `atan`.
pub fn tan1<S: Series>(p: &S, i: usize, prec: Q) -> PResult<S> {
    let mut p1 = p.zero();
    for precx in giant_steps(prec) {
        let tmp = p.sub(&rs_atan(&p1, i, precx)?);
        let tmp = rs_mul(&tmp, &p.one().add(&rs_square(&p1, i, precx)?), i, precx)?;
        p1 = p1.add(&tmp);
    }
    Ok(p1)
}

/// `rs_tan(p, x, prec)`.
pub fn rs_tan<S: Series>(p: &S, i: usize, prec: Q) -> PResult<S> {
    if rs_is_puiseux(p, i)? {
        return rs_puiseux(rs_tan, p, i, prec);
    }
    let c = get_constant_term(p, i)?;
    if !c.is_zero() {
        let (p, c, v) = consts(p, &c, &[GroundFn::Func(Func::Tan)])?;
        let konst = &v[0];
        let p1 = p.sub(&c);
        let t2 = rs_tan(&p1, i, prec)?;
        let t = rs_series_inversion(&p.one().sub(&konst.mul(&t2)), i, prec)?;
        return rs_mul(&konst.add(&t2), &t, i, prec);
    }
    if p.ngens() == 1 {
        tan1(p, i, prec)
    } else {
        rs_fun(p, rs_tan, i, prec)
    }
}

/// `rs_cot(p, x, prec)`.
pub fn rs_cot<S: Series>(p: &S, i: usize, prec: Q) -> PResult<S> {
    if rs_is_puiseux(p, i)? {
        return rs_puiseux(rs_cot, p, i, prec);
    }
    let (i, m) = check_series_var(p, i, "cot")?;
    let prec1 = (prec + m * 2).trunc();
    if m > Q::from_integer(0) && prec1 <= Q::from_integer(0) {
        // The positive-order sine/cosine expansion has no terms at this
        // precision. Report the empty pair before indexing a zero series.
        return Err(bela_polys::domain::PolyError::Value(
            "not enough values to unpack (expected 2, got 0)".into(),
        ));
    }
    let (c, s) = rs_cos_sin(p, i, prec1)?;
    let s = mul_xin(&s, i, -m)?;
    let s = rs_series_inversion(&s, i, prec1)?;
    let res = rs_mul(&c, &s, i, prec1)?;
    let res = mul_xin(&res, i, -m)?;
    rs_trunc(&res, i, prec)
}

/// The series of `cos` (`sine` false) or `sin` without constant terms.
fn cos_or_sin<S: Series>(p: &S, i: usize, prec: Q, sine: bool) -> PResult<S> {
    let o = p.one();
    let mut n = BigInt::from(1);
    let mut c = vec![];
    if sine {
        c.push(p.zero());
    }
    let mut k = 2;
    let end = range_len(prec)? + 2;
    while k < end {
        c.push(div_int(&o, n.clone())?);
        c.push(p.zero());
        n *= if sine { -(k * (k + 1)) } else { -(k * (k - 1)) };
        k += 2;
    }
    rs_series_from_list(p, &c, i, prec, true)
}

/// `(sin(c), cos(c))` (or `sinh`, `cosh`) of the constant term `c`, the
/// ring extended as needed: `(p, c, [f(c), g(c)])`.
fn pair_consts<S: Series>(p: &S, c: &S, hyperbolic: bool) -> PResult<(S, S, Vec<S>)> {
    let fs = if hyperbolic {
        [GroundFn::Func(Func::Sinh), GroundFn::Func(Func::Cosh)]
    } else {
        [GroundFn::Func(Func::Sin), GroundFn::Func(Func::Cos)]
    };
    consts(p, c, &fs)
}

/// `rs_sin(p, x, prec)`.
pub fn rs_sin<S: Series>(p: &S, i: usize, prec: Q) -> PResult<S> {
    if rs_is_puiseux(p, i)? {
        return rs_puiseux(rs_sin, p, i, prec);
    }
    if p.is_zero() {
        return Ok(p.zero());
    }
    let c = get_constant_term(p, i)?;
    if !c.is_zero() {
        let (p, c, v) = pair_consts(p, &c, false)?;
        let (pc, ps) = rs_cos_sin(&p.sub(&c), i, prec)?;
        return Ok(ps.mul(&v[1]).add(&pc.mul(&v[0])));
    }
    if p.len() > 20 && p.ngens() == 1 {
        let t = rs_tan(&div_int(p, 2)?, i, prec)?;
        let t2 = rs_square(&t, i, prec)?;
        let p1 = rs_series_inversion(&p.one().add(&t2), i, prec)?;
        return rs_mul(&p1, &t.mul_ground(&p.dom().from_int(2)), i, prec);
    }
    cos_or_sin(p, i, prec, true)
}

/// `rs_cos(p, x, prec)`.
pub fn rs_cos<S: Series>(p: &S, i: usize, prec: Q) -> PResult<S> {
    if rs_is_puiseux(p, i)? {
        return rs_puiseux(rs_cos, p, i, prec);
    }
    let c = get_constant_term(p, i)?;
    if !c.is_zero() {
        let (p, c, v) = pair_consts(p, &c, false)?;
        let (pc, ps) = rs_cos_sin(&p.sub(&c), i, prec)?;
        return Ok(pc.mul(&v[1]).sub(&ps.mul(&v[0])));
    }
    if p.len() > 20 && p.ngens() == 1 {
        let t = rs_tan(&div_int(p, 2)?, i, prec)?;
        let t2 = rs_square(&t, i, prec)?;
        let p1 = rs_series_inversion(&p.one().add(&t2), i, prec)?;
        return rs_mul(&p1, &p.one().sub(&t2), i, prec);
    }
    cos_or_sin(p, i, prec, false)
}

/// `rs_cos_sin(p, x, prec)`: `(cos(p), sin(p))`.
pub fn rs_cos_sin<S: Series>(p: &S, i: usize, prec: Q) -> PResult<(S, S)> {
    if rs_is_puiseux(p, i)? {
        return rs_puiseux_pair(rs_cos_sin, p, i, prec);
    }
    if p.is_zero() {
        return Ok((p.one(), p.zero()));
    }
    let c = get_constant_term(p, i)?;
    if !c.is_zero() {
        let (p, c, v) = pair_consts(p, &c, false)?;
        let (pc, ps) = rs_cos_sin(&p.sub(&c), i, prec)?;
        let (t1, t2) = (&v[0], &v[1]);
        return Ok((pc.mul(t2).sub(&ps.mul(t1)), pc.mul(t1).add(&ps.mul(t2))));
    }
    if p.len() > 20 && p.ngens() == 1 {
        let t = rs_tan(&div_int(p, 2)?, i, prec)?;
        let t2 = rs_square(&t, i, prec)?;
        let p1 = rs_series_inversion(&p.one().add(&t2), i, prec)?;
        let two_t = t.mul_ground(&p.dom().from_int(2));
        return Ok((
            rs_mul(&p1, &p.one().sub(&t2), i, prec)?,
            rs_mul(&p1, &two_t, i, prec)?,
        ));
    }
    Ok((
        cos_or_sin(p, i, prec, false)?,
        cos_or_sin(p, i, prec, true)?,
    ))
}

/// `(exp(p) + exp(-p))/2` and `(exp(p) - exp(-p))/2`.
fn cosh_sinh_exp<S: Series>(p: &S, i: usize, prec: Q) -> PResult<(S, S)> {
    let t = rs_exp(p, i, prec)?;
    let t1 = rs_series_inversion(&t, i, prec)?;
    Ok((div_int(&t.add(&t1), 2)?, div_int(&t.sub(&t1), 2)?))
}

/// `rs_sinh(p, x, prec)`.
pub fn rs_sinh<S: Series>(p: &S, i: usize, prec: Q) -> PResult<S> {
    if rs_is_puiseux(p, i)? {
        return rs_puiseux(rs_sinh, p, i, prec);
    }
    if p.is_zero() {
        return Ok(p.zero());
    }
    let c = get_constant_term(p, i)?;
    if !c.is_zero() {
        let (p, c, v) = pair_consts(p, &c, true)?;
        let (ch, sh) = rs_cosh_sinh(&p.sub(&c), i, prec)?;
        return Ok(sh.mul(&v[1]).add(&ch.mul(&v[0])));
    }
    Ok(cosh_sinh_exp(p, i, prec)?.1)
}

/// `rs_cosh(p, x, prec)`.
pub fn rs_cosh<S: Series>(p: &S, i: usize, prec: Q) -> PResult<S> {
    if rs_is_puiseux(p, i)? {
        return rs_puiseux(rs_cosh, p, i, prec);
    }
    if p.is_zero() {
        return Ok(p.one());
    }
    let c = get_constant_term(p, i)?;
    if !c.is_zero() {
        let (p, c, v) = pair_consts(p, &c, true)?;
        let (ch, sh) = rs_cosh_sinh(&p.sub(&c), i, prec)?;
        return Ok(ch.mul(&v[1]).add(&sh.mul(&v[0])));
    }
    Ok(cosh_sinh_exp(p, i, prec)?.0)
}

/// `rs_cosh_sinh(p, x, prec)`: `(cosh(p), sinh(p))`.
pub fn rs_cosh_sinh<S: Series>(p: &S, i: usize, prec: Q) -> PResult<(S, S)> {
    if rs_is_puiseux(p, i)? {
        return rs_puiseux_pair(rs_cosh_sinh, p, i, prec);
    }
    if p.is_zero() {
        return Ok((p.one(), p.zero()));
    }
    let c = get_constant_term(p, i)?;
    if !c.is_zero() {
        let (p, c, v) = pair_consts(p, &c, true)?;
        let (ch, sh) = rs_cosh_sinh(&p.sub(&c), i, prec)?;
        let (t1, t2) = (&v[0], &v[1]);
        return Ok((ch.mul(t2).add(&sh.mul(t1)), sh.mul(t2).add(&ch.mul(t1))));
    }
    cosh_sinh_exp(p, i, prec)
}

/// `_tanh(p, x, prec)`: Newton's iteration on `atanh`.
pub fn tanh_small<S: Series>(p: &S, i: usize, prec: Q) -> PResult<S> {
    let mut p1 = p.zero();
    for precx in giant_steps(prec) {
        let tmp = p.sub(&rs_atanh(&p1, i, precx)?);
        let tmp = rs_mul(&tmp, &p.one().sub(&rs_square(&p1, i, prec)?), i, precx)?;
        p1 = p1.add(&tmp);
    }
    Ok(p1)
}

/// `rs_tanh(p, x, prec)`.
pub fn rs_tanh<S: Series>(p: &S, i: usize, prec: Q) -> PResult<S> {
    if rs_is_puiseux(p, i)? {
        return rs_puiseux(rs_tanh, p, i, prec);
    }
    let c = get_constant_term(p, i)?;
    if !c.is_zero() {
        let (p, c, v) = consts(p, &c, &[GroundFn::Func(Func::Tanh)])?;
        let konst = &v[0];
        let t1 = rs_tanh(&p.sub(&c), i, prec)?;
        let t = rs_series_inversion(&p.one().add(&konst.mul(&t1)), i, prec)?;
        return rs_mul(&konst.add(&t1), &t, i, prec);
    }
    if p.ngens() == 1 {
        tanh_small(p, i, prec)
    } else {
        rs_fun(p, tanh_small, i, prec)
    }
}

#[cfg(test)]
#[path = "trig/tests.rs"]
mod tests;
