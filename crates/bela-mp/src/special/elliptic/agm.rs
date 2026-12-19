//! The arithmetic-geometric mean and the complete elliptic integrals
//! `K(m)` and `E(m)` of `mpmath/libmp/libhyper.py` (`mpf_agm`,
//! `mpc_agm`, `mpf_ellipk`, `mpc_ellipk`, `mpf_ellipe`, `mpc_ellipe`).

use num_traits::Zero;

use crate::elefun::{agm_fixed, mpf_pi};
use crate::mpc::*;
use crate::mpf::*;

const RF: Rnd = ROUND_FAST;

/// `mpf_agm(a, b, prec, rnd)` for nonnegative `a`, `b`.
fn mpf_agm(a: &Mpf, b: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    if a.sign == 1 || b.sign == 1 {
        return Err(MpError::ComplexResult);
    }
    if a.man.is_zero() || b.man.is_zero() {
        if a.is_nan() || b.is_nan() {
            return Ok(Mpf::nan());
        }
        if a.is_inf() {
            return Ok(if b.is_zero() { Mpf::nan() } else { Mpf::inf() });
        }
        if b.is_inf() {
            return Ok(if a.is_zero() { Mpf::nan() } else { Mpf::inf() });
        }
        return Ok(Mpf::zero());
    }
    let wp = prec + 20;
    let (mut a, mut b) = (a.clone(), b.clone());
    let mut amag = a.exp.clone() + a.bc;
    let mut bmag = b.exp.clone() + b.bc;
    let mut abs_mag_delta = (&amag - &bmag).abs();
    if abs_mag_delta > 10 {
        while abs_mag_delta > 10 {
            let na = mpf_shift(&mpf_add(&a, &b, wp, RF), -1);
            let nb = mpf_sqrt(&mpf_mul(&a, &b, wp, RF), wp, RF)?;
            a = na;
            b = nb;
            abs_mag_delta /= 2;
        }
        amag = a.exp.clone() + a.bc;
        bmag = b.exp.clone() + b.bc;
    }
    let min_mag = amag.clone().min(bmag.clone());
    let max_mag = amag.max(bmag);
    let mut n = crate::exponent::Exponent::ZERO;
    if min_mag < -8 {
        n = -min_mag;
    } else if max_mag > 20 {
        n = -max_mag;
    }
    if n != 0 {
        a = mpf_shift(&a, n.clone());
        b = mpf_shift(&b, n.clone());
    }
    let g = agm_fixed(&to_fixed(&a, wp), &to_fixed(&b, wp));
    Ok(from_man_exp(g, -wp - n, prec, rnd))
}

/// `mpc_agm(a, b, prec)` (unrounded, as mpmath returns it).
fn mpc_agm(a: &Mpc, b: &Mpc, prec: i64) -> MpResult<Mpc> {
    if mpc_is_infnan(a) || mpc_is_infnan(b) {
        return Ok((Mpf::nan(), Mpf::nan()));
    }
    let zero = (Mpf::zero(), Mpf::zero());
    if *a == zero || *b == zero || mpc_neg(a, 0, RF) == *b {
        return Ok(zero);
    }
    let wp = prec + 20;
    let eps = mpf_shift(&Mpf::one(), -wp + 10);
    let (mut a, mut b) = (a.clone(), b.clone());
    loop {
        let a1 = mpc_shift(&mpc_add(&a, &b, wp, RF), -1);
        let b1 = mpc_sqrt(&mpc_mul(&a, &b, wp, RF), wp, RF)?;
        a = a1;
        b = b1;
        let (aa, ab) = (mpc_abs(&a, 10, RF)?, mpc_abs(&b, 10, RF)?);
        let size = if mpf_gt(&ab, &aa) { ab } else { aa };
        let err = mpc_abs(&mpc_sub(&a, &b, 10, RF), 10, RF)?;
        if size.is_zero() || mpf_lt(&err, &mpf_mul(&eps, &size, 0, RF)) {
            return Ok(a);
        }
    }
}

/// `mpf_ellipk(x, prec, rnd)`.
pub(crate) fn mpf_ellipk(x: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    if x.man.is_zero() {
        if x.is_zero() {
            return Ok(mpf_shift(&mpf_pi(prec, rnd), -1));
        }
        if x.is_ninf() {
            return Ok(Mpf::zero());
        }
        if x.is_nan() {
            return Ok(x.clone());
        }
    }
    if *x == Mpf::one() {
        return Ok(Mpf::inf());
    }
    let wp = prec + 15;
    let a = mpf_sqrt(&mpf_sub(&Mpf::one(), x, wp, RF), wp, RF)?;
    let v = mpf_agm(&Mpf::one(), &a, wp, RF)?;
    let r = mpf_div(&mpf_pi(wp, RF), &v, prec, rnd)?;
    Ok(mpf_shift(&r, -1))
}

/// `mpc_ellipk(z, prec, rnd)`.
pub(crate) fn mpc_ellipk(z: &Mpc, prec: i64, rnd: Rnd) -> MpResult<Mpc> {
    let (re, im) = z;
    if im.is_zero() {
        if re.is_inf() {
            return Ok((Mpf::zero(), Mpf::zero()));
        }
        if mpf_le(re, &Mpf::one()) {
            return Ok((mpf_ellipk(re, prec, rnd)?, Mpf::zero()));
        }
    }
    let wp = prec + 15;
    let a = mpc_sqrt(&mpc_sub(&mpc_one(), z, wp, RF), wp, RF)?;
    let v = mpc_agm(&mpc_one(), &a, wp)?;
    let r = mpc_mpf_div(&mpf_pi(wp, RF), &v, prec, rnd)?;
    Ok(mpc_shift(&r, -1))
}

/// `mpf_ellipe(x, prec, rnd)`.
pub(crate) fn mpf_ellipe(x: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    if x.man.is_zero() {
        if x.is_zero() {
            return Ok(mpf_shift(&mpf_pi(prec, rnd), -1));
        }
        if x.is_ninf() {
            return Ok(Mpf::inf());
        }
        if x.is_nan() {
            return Ok(x.clone());
        }
        if x.is_inf() {
            return Err(MpError::ComplexResult);
        }
    }
    if *x == Mpf::one() {
        return Ok(Mpf::one());
    }
    let wp = prec + 20;
    let mag = x.exp.clone() + x.bc;
    if mag < -wp {
        return Ok(mpf_shift(&mpf_pi(prec, rnd), -1));
    }
    let p = mag.max(crate::exponent::Exponent::ZERO) - wp;
    let h = mpf_shift(&Mpf::one(), p.clone());
    let k = mpf_ellipk(x, 2 * wp, RF)?;
    let kh = mpf_ellipk(&mpf_sub(x, &h, 0, RF), 2 * wp, RF)?;
    let kdiff = mpf_shift(&mpf_sub(&k, &kh, 0, RF), -p);
    let t = mpf_sub(&Mpf::one(), x, 0, RF);
    let b = mpf_mul(&kdiff, &mpf_shift(x, 1), wp, RF);
    Ok(mpf_mul(&t, &mpf_add(&k, &b, 0, RF), prec, rnd))
}

/// `mpc_ellipe(z, prec, rnd)`.
pub(crate) fn mpc_ellipe(z: &Mpc, prec: i64, rnd: Rnd) -> MpResult<Mpc> {
    let (re, im) = z;
    if im.is_zero() {
        if re.is_inf() {
            return Ok((Mpf::zero(), Mpf::inf()));
        }
        if mpf_le(re, &Mpf::one()) {
            return Ok((mpf_ellipe(re, prec, rnd)?, Mpf::zero()));
        }
    }
    let wp = prec + 15;
    let mag = mpc_abs(z, 1, RF)?;
    let p = (mag.exp.clone() + mag.bc).max(crate::exponent::Exponent::ZERO) - wp;
    let h = mpf_shift(&Mpf::one(), p.clone());
    let k = mpc_ellipk(z, 2 * wp, RF)?;
    let kh = mpc_ellipk(&mpc_add_mpf(z, &h, 2 * wp, RF), 2 * wp, RF)?;
    let kdiff = mpc_shift(&mpc_sub(&kh, &k, wp, RF), -p);
    let t = mpc_sub(&mpc_one(), z, wp, RF);
    let b = mpc_mul(&kdiff, &mpc_shift(z, 1), wp, RF);
    Ok(mpc_mul(&t, &mpc_add(&k, &b, wp, RF), prec, rnd))
}
