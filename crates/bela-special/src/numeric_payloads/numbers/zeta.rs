//! mpmath's `zeta(s, a)` (Hurwitz, complex `s` and `a`), `bernpoly` and
//! `eulerpoly`, at a working precision.
//!
//! `zeta` follows `mpmath/functions/zeta.py`: the exact values at `s = 0`
//! and the nonpositive integers, `mpf_zeta` for real `s` and `a = 1`, and
//! otherwise Euler-Maclaurin summation, repeated with more precision while
//! the two parts cancel.
#[allow(unused_imports)]
use crate::prelude::*;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive};
use bela_mp::mpf::{MpError, MpResult, Mpf, Rnd};

use super::cx::C;
use bela_ntheory::combinatorial::gamma::bernoulli_poly_coeffs;
use bela_ntheory::combinatorial::seq;

const RND: Rnd = Rnd::Nearest;

/// `B_n` as a complex number at `wp`.
fn bern(n: u64, wp: i64) -> MpResult<C> {
    let b = seq::bernoulli_number(n);
    C::rat(b.numer(), b.denom(), wp)
}

/// A polynomial with rational coefficients (constant term first) at `z`,
/// by Horner's rule.
fn horner(coeffs: &[BigRational], z: &C) -> MpResult<C> {
    let mut acc = C::int(0, z.wp);
    for c in coeffs.iter().rev() {
        acc = acc.mul(z).add(&C::rat(c.numer(), c.denom(), z.wp)?);
    }
    Ok(acc)
}

/// Extra bits for evaluating a degree-`n` polynomial at `z`.
fn poly_guard(n: u64, z: &C) -> i64 {
    20 + 2 * n as i64
        + (n as i64)
            * z.mag()
                .clamp(0.into(), 64.into())
                .to_i64()
                .expect("clamped polynomial guard")
}

/// `mpmath.bernpoly(n, z)`.
pub(super) fn bernpoly(n: u64, z: &C) -> MpResult<C> {
    let wp = z.wp;
    let w = z.at(wp + poly_guard(n, z));
    Ok(horner(&bernoulli_poly_coeffs(n as usize), &w)?.at(wp))
}

/// `mpmath.eulerpoly(n, z)`.
pub(super) fn eulerpoly(n: u64, z: &C) -> MpResult<C> {
    let wp = z.wp;
    let w = z.at(wp + poly_guard(n, z));
    Ok(horner(&seq::euler_poly(n), &w)?.at(wp))
}

/// `mpmath.zeta(s, a)`.
pub(super) fn zeta(s: &C, a: &C) -> MpResult<C> {
    let wp = s.wp;
    if s.is_zero() {
        // 0.5 - a
        return Ok(C::real(Mpf::half(), wp).sub(a));
    }
    let nonfinite = |m: &Mpf| m.is_inf() || m.is_ninf() || m.is_nan();
    if nonfinite(&s.z.0) || nonfinite(&s.z.1) {
        // `zeta(s, a)` is 1 at `Re(s) = +inf`; otherwise `s*0` (or `1/s`
        // for nan), which is nan.
        if s.z.0.is_inf() && !s.z.1.is_nan() {
            return Ok(C::int(1, wp));
        }
        let im = if s.is_real() { Mpf::zero() } else { Mpf::nan() };
        return Ok(C::new((Mpf::nan(), im), wp));
    }
    if nonfinite(&a.z.0) || nonfinite(&a.z.1) {
        // mpmath sums without end here.
        return Err(MpError::Value("zeta: infinite a"));
    }
    let a_one = a.as_int().is_some_and(|v| v.is_one());
    if s.is_real() && a_one {
        let v = bela_mp::gammazeta::mpf_zeta(s.re(), wp, RND, false)?;
        return Ok(C::real(v, wp));
    }
    if let Some(k) = s.as_int() {
        if k.is_one() {
            return Ok(C::real(Mpf::inf(), wp));
        }
        if !k.is_positive() {
            // bernpoly(1 - n, a) / (n - 1)
            let m = (BigInt::one() - &k)
                .to_u64()
                .ok_or(MpError::Value("zeta"))?;
            let b = bernpoly(m, &a.at(wp + 10))?;
            let d = C::int(k.to_i64().ok_or(MpError::Value("zeta"))? - 1, wp + 10);
            return Ok(b.div(&d)?.at(wp));
        }
    }
    let mut extra = 10;
    loop {
        let p = wp + extra;
        let (t1, t2) = hurwitz_em(&s.at(p), &a.at(p))?;
        let sum = t1.add(&t2);
        let cancellation = t1.mag() - sum.mag();
        if cancellation < extra {
            return Ok(sum.at(wp));
        }
        extra = (2 * extra).max(bela_mp::mpf::precision(&(cancellation + 5))?);
        if extra > 100 * wp.max(10) {
            return Err(MpError::Value("zeta: too much cancellation"));
        }
    }
}

/// Euler-Maclaurin summation of `zeta(s, a)`: the truncated series and
/// the tail, at the precision of `s`.
fn hurwitz_em(s: &C, a: &C) -> MpResult<(C, C)> {
    let wp = s.wp;
    let negs = s.neg();
    let s1 = s.sub(&C::int(1, wp));
    let abs_s = s
        .mag()
        .clamp(0.into(), 20.into())
        .to_i64()
        .expect("clamped Euler-Maclaurin guard");
    // Enough terms that `|a + M|` dwarfs `|s|`, and past `-Re(a)`.
    let re_a = a.re().clone();
    let shift = if re_a.sign == 1 {
        bela_mp::mpf::to_int(&re_a, None)?
            .abs()
            .to_i64()
            .unwrap_or(0)
            + 1
    } else {
        0
    };
    let mut m = (wp / 3).max(10) + (1i64 << abs_s.min(20)) + shift;
    let tol = -wp - 4;
    loop {
        // sum((a + k)**(-s), k = 0..M-1)
        let mut lsum = C::int(0, wp);
        for k in 0..m {
            let ak = a.add(&C::int(k, wp));
            lsum = lsum.add(&ak.pow(&negs)?);
        }
        let ma = a.add(&C::int(m, wp));
        let mas = ma.pow(&negs)?;
        // (a + M)**(1 - s)/(s - 1) + (a + M)**(-s)/2
        let mut tail = ma.mul(&mas).div(&s1)?.add(&mas.shift(-1));
        // B_2j/(2j)! * s(s+1)...(s+2j-2) * (a + M)**(-s-2j+1)
        let rma = C::int(1, wp).div(&ma)?;
        let rma2 = rma.mul(&rma);
        let mut r = mas.mul(&rma); // (a+M)**(-s-1)
        let mut rising = s.clone(); // s(s+1)...(s+2j-2)
        let mut fact = BigInt::from(2); // (2j)!
        let mut converged = false;
        let mut prev_mag = bela_mp::exponent::Exponent::from(i64::MAX);
        for j in 1..=(4 * wp + 40) {
            let j2 = 2 * j as u64;
            let b = bern(j2, wp)?;
            let t = rising
                .mul(&r)
                .mul(&b)
                .div(&C::rat(&fact, &BigInt::one(), wp)?)?;
            tail = tail.add(&t);
            let tm = t.mag();
            if t.is_zero() || tm < tail.mag().max(lsum.mag()) + tol {
                converged = true;
                break;
            }
            if tm > &prev_mag + 2 && j > 4 {
                break;
            }
            prev_mag = tm;
            let jj = j2 as i64;
            rising = rising
                .mul(&s.add(&C::int(jj - 1, wp)))
                .mul(&s.add(&C::int(jj, wp)));
            r = r.mul(&rma2);
            fact *= BigInt::from((jj + 1) * (jj + 2));
        }
        if converged {
            return Ok((lsum, tail));
        }
        m *= 2;
        if m > 1 << 22 {
            return Err(MpError::Value("zeta: no convergence"));
        }
    }
}

/// `mpmath.zeta(s, a)` for a real `a = p/q` given exactly.
pub(super) fn zeta_q(s: &C, p: i64, q: i64) -> MpResult<C> {
    let a = C::rat(&BigInt::from(p), &BigInt::from(q), s.wp)?;
    zeta(s, &a)
}
