//! mpmath's `expm1`, `log1p`, `log10` and `hypot`, through which SymPy's
//! `Function._eval_evalf` evaluates the C99 functions of
//! `sympy.codegen.cfunctions` (`mpmath/functions/functions.py`,
//! `ctx_base.sum_accurately`).
//!
//! Ported from mpmath 1.3, Copyright (c) Fredrik Johansson and mpmath
//! contributors, BSD-3-Clause.

use crate::elefun as ef;
use crate::mpc::{self as mc, Mpc};
use crate::mpf::{self as mp, MpError, MpResult, Mpf};

use super::MpNum;

const RND: crate::mpf::Rnd = crate::mpf::Rnd::Nearest;

/// `ctx.mag(x)`: `None` for zero (minus infinity).
fn mag(x: &MpNum) -> Option<crate::exponent::Exponent> {
    let m = |f: &Mpf| (*f != Mpf::zero()).then(|| f.exp.clone() + f.bc);
    match x {
        MpNum::R(f) => m(f),
        MpNum::C((a, b)) => match (m(a), m(b)) {
            (Some(p), Some(q)) => Some(p.max(q)),
            (p, q) => p.or(q),
        },
    }
}

fn as_mpc(x: &MpNum) -> Mpc {
    match x {
        MpNum::R(f) => (f.clone(), Mpf::zero()),
        MpNum::C(z) => z.clone(),
    }
}

fn add(a: &MpNum, b: &MpNum, prec: i64) -> MpNum {
    match (a, b) {
        (MpNum::R(x), MpNum::R(y)) => MpNum::R(mp::mpf_add(x, y, prec, RND)),
        _ => MpNum::C(mc::mpc_add(&as_mpc(a), &as_mpc(b), prec, RND)),
    }
}

fn mul(a: &MpNum, b: &MpNum, prec: i64) -> MpNum {
    match (a, b) {
        (MpNum::R(x), MpNum::R(y)) => MpNum::R(mp::mpf_mul(x, y, prec, RND)),
        _ => MpNum::C(mc::mpc_mul(&as_mpc(a), &as_mpc(b), prec, RND)),
    }
}

fn half(x: &MpNum) -> MpNum {
    match x {
        MpNum::R(f) => MpNum::R(mp::mpf_shift(f, -1)),
        MpNum::C(z) => MpNum::C(mc::mpc_shift(z, -1)),
    }
}

fn neg(x: &MpNum, prec: i64) -> MpNum {
    match x {
        MpNum::R(f) => MpNum::R(mp::mpf_neg(f, prec, RND)),
        MpNum::C((a, b)) => MpNum::C((mp::mpf_neg(a, prec, RND), mp::mpf_neg(b, prec, RND))),
    }
}

fn exp(x: &MpNum, prec: i64) -> MpNum {
    match x {
        MpNum::R(f) => MpNum::R(ef::mpf_exp(f, prec, RND)),
        MpNum::C(z) => MpNum::C(mc::mpc_exp(z, prec, RND)),
    }
}

fn ln(x: &MpNum, prec: i64) -> MpResult<MpNum> {
    match x {
        MpNum::R(f) => match ef::mpf_log(f, prec, RND) {
            Ok(v) => Ok(MpNum::R(v)),
            Err(MpError::ComplexResult) => {
                Ok(MpNum::C(mc::mpc_log(&(f.clone(), Mpf::zero()), prec, RND)?))
            }
            Err(e) => Err(e),
        },
        MpNum::C(z) => Ok(MpNum::C(mc::mpc_log(z, prec, RND)?)),
    }
}

fn div(a: &MpNum, b: &MpNum, prec: i64) -> MpResult<MpNum> {
    Ok(match (a, b) {
        (MpNum::R(x), MpNum::R(y)) => MpNum::R(mp::mpf_div(x, y, prec, RND)?),
        _ => MpNum::C(mc::mpc_div(&as_mpc(a), &as_mpc(b), prec, RND)?),
    })
}

fn one() -> MpNum {
    MpNum::R(Mpf::one())
}

/// `ctx.sum_accurately(lambda: iter([f(wp), -1]), 1)` at precision `prec`:
/// the sum at enough extra precision to make up for the cancellation.
fn sum_minus_one(f: impl Fn(i64) -> MpNum, prec: i64) -> MpNum {
    let mut extraprec = 10;
    loop {
        let wp = prec + extraprec + 5;
        let mut max_mag: Option<crate::exponent::Exponent> = None;
        let mut sum_mag: Option<crate::exponent::Exponent> = None;
        let mut s = MpNum::R(Mpf::zero());
        for term in [f(wp), neg(&one(), wp)] {
            s = add(&s, &term, wp);
            if !term.is_zero() {
                let tm = mag(&term);
                max_mag = max_mag.max(tm.clone());
                sum_mag = mag(&s);
                if let (Some(sm), Some(tm)) = (sum_mag.clone(), tm)
                    && sm - tm > wp
                {
                    break;
                }
            }
        }
        // `max_mag - sum_mag`, a zero sum's magnitude being minus infinity.
        let cancellation = match (max_mag, sum_mag) {
            (Some(m), Some(s)) => m - s,
            (None, _) => return s,
            (Some(_), None) => crate::exponent::Exponent::from(i64::MAX),
        };
        if cancellation < extraprec {
            return s;
        }
        extraprec += cancellation
            .min(wp.into())
            .to_i64()
            .expect("cancellation increment bounded by working precision");
    }
}

/// mpmath's `expm1(x)` (`defun_wrapped`) at precision `prec`.
pub fn expm1(x: &MpNum, prec: i64) -> MpResult<MpNum> {
    let wp = prec + 10;
    if x.is_zero() {
        return Ok(MpNum::R(Mpf::zero()));
    }
    let r = if mag(x).is_some_and(|m| m < -wp) {
        // x + 0.5*x**2
        add(x, &half(&mul(x, x, wp)), wp)
    } else {
        sum_minus_one(|p| exp(x, p), wp)
    };
    Ok(r.pos(prec))
}

/// mpmath's `log1p(x)` (`defun_wrapped`) at precision `prec`.
pub fn log1p(x: &MpNum, prec: i64) -> MpResult<MpNum> {
    let wp = prec + 10;
    if x.is_zero() {
        return Ok(MpNum::R(Mpf::zero()));
    }
    let r = if mag(x).is_some_and(|m| m < -wp) {
        // x - 0.5*x**2
        add(x, &neg(&half(&mul(x, x, wp)), wp), wp)
    } else {
        ln(&add(&one(), x, 2 * wp), wp)?
    };
    Ok(r.pos(prec))
}

/// mpmath's `log10(x)`: `ln(x, prec=wp)/ln(10, prec=wp)`, `wp = prec + 20`.
pub fn log10(x: &MpNum, prec: i64) -> MpResult<MpNum> {
    let wp = prec + 20;
    let ten = MpNum::R(mp::from_int(10, wp, RND));
    div(&ln(x, wp)?, &ln(&ten, wp)?, prec)
}

/// mpmath's `hypot(x, y)` (both real).
pub fn hypot(x: &MpNum, y: &MpNum, prec: i64) -> MpResult<MpNum> {
    match (x, y) {
        (MpNum::R(a), MpNum::R(b)) => Ok(MpNum::R(mp::mpf_hypot(a, b, prec, RND)?)),
        _ => Err(MpError::Value("hypot of complex numbers")),
    }
}

#[cfg(test)]
#[path = "c99/tests.rs"]
mod tests;
