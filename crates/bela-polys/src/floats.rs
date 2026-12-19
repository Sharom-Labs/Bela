//! The inexact domains `RR` and `CC` (`RealField`, `ComplexField` over
//! mpmath contexts), from `sympy/polys/domains/realfield.py`,
//! `complexfield.py` and `mpelements.py`. Arithmetic rounds to the field's
//! precision to nearest, as an mpmath context does; `bela-mp` reproduces
//! mpmath bit for bit.

use num_bigint::BigInt;
use num_integer::Integer as _;
use num_rational::BigRational;
use num_traits::{One as _, Signed as _, Zero as _};
use bela_mp::mpc::{self as mc, Mpc};
use bela_mp::mpf::{self as mp, Mpf, Rnd};

use crate::domain::{PResult, PolyError};

const RND: Rnd = Rnd::Nearest;

fn mp_err(_: mp::MpError) -> PolyError {
    PolyError::ZeroDivision
}

/// `context.mpf(n)` for an integer.
pub fn r_int(n: &BigInt, prec: i64) -> Mpf {
    mp::from_int(n.clone(), prec, RND)
}

/// `RR.from_QQ`: `mpf(p) / int(q)`.
pub fn r_rat(q: &BigRational, prec: i64) -> Mpf {
    let p = r_int(q.numer(), prec);
    let d = mp::from_int(q.denom().clone(), 0, RND);
    mp::mpf_div(&p, &d, prec, RND).expect("nonzero denominator")
}

pub fn r_add(a: &Mpf, b: &Mpf, prec: i64) -> Mpf {
    mp::mpf_add(a, b, prec, RND)
}

pub fn r_sub(a: &Mpf, b: &Mpf, prec: i64) -> Mpf {
    mp::mpf_sub(a, b, prec, RND)
}

pub fn r_mul(a: &Mpf, b: &Mpf, prec: i64) -> Mpf {
    mp::mpf_mul(a, b, prec, RND)
}

/// `n * x` for a Python `int` `n` (one rounding, as mpmath's `__mul__`).
pub fn r_mul_int(a: &Mpf, n: &BigInt, prec: i64) -> Mpf {
    mp::mpf_mul_int(a, n, prec, RND)
}

/// `n * z` for a Python `int` `n`.
pub fn c_mul_int(a: &Mpc, n: &BigInt, prec: i64) -> Mpc {
    mc::mpc_mul_int(a, n, prec, RND)
}

pub fn r_div(a: &Mpf, b: &Mpf, prec: i64) -> PResult<Mpf> {
    mp::mpf_div(a, b, prec, RND).map_err(mp_err)
}

pub fn r_neg(a: &Mpf, prec: i64) -> Mpf {
    mp::mpf_neg(a, prec, RND)
}

pub fn r_abs(a: &Mpf, prec: i64) -> Mpf {
    mp::mpf_abs(a, prec, RND)
}

pub fn r_pow(a: &Mpf, n: usize, prec: i64) -> Mpf {
    mp::finish(mp::mpf_pow_int(a, &BigInt::from(n), prec, RND))
}

/// `mpf(x)` in a context of precision `prec`.
pub fn r_pos(a: &Mpf, prec: i64) -> Mpf {
    mp::mpf_pos(a, prec, RND)
}

/// `not mpf`: only `fzero` is false.
pub fn r_is_zero(a: &Mpf) -> bool {
    *a == Mpf::zero()
}

pub fn r_lt(a: &Mpf, b: &Mpf) -> bool {
    mp::mpf_lt(a, b)
}

pub fn r_cmp(a: &Mpf, b: &Mpf) -> std::cmp::Ordering {
    mp::mpf_cmp(a, b).cmp(&0)
}

pub fn r_sign(a: &Mpf) -> i32 {
    mp::mpf_cmp(a, &Mpf::zero())
}

/// `max(2**prec // 200, 99)`, the largest denominator of `to_rational`.
pub fn max_denom(prec: i64) -> BigInt {
    let m: BigInt = (BigInt::one() << prec as usize).div_floor(&BigInt::from(200));
    m.max(BigInt::from(99))
}

/// `RealField.to_rational(element, limit=True)`: the exact value, or the
/// best approximation with a denominator up to `max_denom`.
pub fn to_rational(s: &Mpf, max_denom: &BigInt, limit: bool) -> PResult<(BigInt, BigInt)> {
    // Exact conversion materializes 2**abs(exp), even when denominator
    // limiting is requested. Refuse astronomical allocations before num-bigint
    // reaches its infallible allocator (which would abort the Python process).
    // A trillion bits already requires 128 GiB, beyond a practical coefficient.
    // mpmath's `man << exp`, or `1 << -exp` for the denominator.
    let one = BigInt::one();
    let shift = if s.exp.is_negative() {
        bela_mp::int::check_shl(&one, -s.exp.clone())
    } else {
        bela_mp::int::check_shl(&s.man, s.exp.clone())
    };
    let shift_error = |e| match e {
        mp::MpError::Memory => PolyError::Memory,
        mp::MpError::ShiftOverflow => PolyError::ShiftOverflow,
        _ => PolyError::Overflow("too many digits in integer".into()),
    };
    shift.map_err(shift_error)?;
    let (p, q) = mp::to_rational(s).map_err(|e| match e {
        mp::MpError::Value(message) => PolyError::Value(message.into()),
        mp::MpError::Memory => PolyError::Memory,
        mp::MpError::ShiftOverflow => PolyError::ShiftOverflow,
        mp::MpError::Overflow => PolyError::Overflow("too many digits in integer".into()),
        mp::MpError::OverflowMessage(message) => PolyError::Overflow(message.into()),
        e => mp_err(e),
    })?;
    if !limit || q <= *max_denom {
        return Ok((p, q));
    }
    let (mut p0, mut q0, mut p1, mut q1) =
        (BigInt::zero(), BigInt::one(), BigInt::one(), BigInt::zero());
    let (mut n, mut d) = (p.clone(), q.clone());
    loop {
        let a = n.div_floor(&d);
        let q2 = &q0 + &a * &q1;
        if q2 > *max_denom {
            break;
        }
        let np1 = &p0 + &a * &p1;
        p0 = std::mem::replace(&mut p1, np1);
        q0 = std::mem::replace(&mut q1, q2);
        let nd = &n - &a * &d;
        n = std::mem::replace(&mut d, nd);
    }
    let k = (max_denom - &q0).div_floor(&q1);
    let number = BigRational::new(p.clone(), q.clone());
    let bound1 = BigRational::new(&p0 + &k * &p1, &q0 + &k * &q1);
    let bound2 = BigRational::new(p1, q1);
    if bound2.is_zero() || bound1.is_zero() {
        return Ok((p, q));
    }
    if (&bound2 - &number).abs() <= (&bound1 - &number).abs() {
        Ok((bound2.numer().clone(), bound2.denom().clone()))
    } else {
        Ok((bound1.numer().clone(), bound1.denom().clone()))
    }
}

// -- complex ---------------------------------------------------------------------

pub fn c_add(a: &Mpc, b: &Mpc, prec: i64) -> Mpc {
    mc::mpc_add(a, b, prec, RND)
}

pub fn c_sub(a: &Mpc, b: &Mpc, prec: i64) -> Mpc {
    mc::mpc_sub(a, b, prec, RND)
}

pub fn c_mul(a: &Mpc, b: &Mpc, prec: i64) -> Mpc {
    mc::mpc_mul(a, b, prec, RND)
}

pub fn c_div(a: &Mpc, b: &Mpc, prec: i64) -> PResult<Mpc> {
    mc::mpc_div(a, b, prec, RND).map_err(mp_err)
}

pub fn c_neg(a: &Mpc, prec: i64) -> Mpc {
    mc::mpc_neg(a, prec, RND)
}

/// `abs(z)`: the modulus, a real.
pub fn c_abs(a: &Mpc, prec: i64) -> Mpf {
    mc::mpc_abs(a, prec, RND).expect("a finite modulus")
}

pub fn c_pow(a: &Mpc, n: usize, prec: i64) -> Mpc {
    mc::mpc_pow_int(a, &BigInt::from(n), prec, RND).expect("nonnegative power")
}

/// `context.mpc(x, y)`.
pub fn c_new(x: &Mpf, y: &Mpf, prec: i64) -> Mpc {
    (r_pos(x, prec), r_pos(y, prec))
}

/// `CC.from_QQ`: `mpc(p) / int(q)`.
pub fn c_rat(q: &BigRational, prec: i64) -> Mpc {
    let z = (r_int(q.numer(), prec), Mpf::zero());
    let d = mp::from_int(q.denom().clone(), 0, RND);
    mc::mpc_div_mpf(&z, &d, prec, RND).expect("nonzero denominator")
}

/// `CC.from_GaussianRationalField`: `mpc(xp)/xq + mpc(0, yp)/yq`.
pub fn c_gauss_rat(x: &BigRational, y: &BigRational, prec: i64) -> Mpc {
    let a = c_rat(x, prec);
    let yz = (Mpf::zero(), r_int(y.numer(), prec));
    let d = mp::from_int(y.denom().clone(), 0, RND);
    let b = mc::mpc_div_mpf(&yz, &d, prec, RND).expect("nonzero denominator");
    c_add(&a, &b, prec)
}

#[cfg(test)]
#[path = "floats/rational_tests.rs"]
mod rational_tests;
