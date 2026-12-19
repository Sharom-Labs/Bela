//! Sine and cosine integrals of mpmath's `libmp/libhyper.py`:
//! `mpf_ci_si`, `mpf_ci`, `mpf_si`, `mpc_ci`, `mpc_si` and their
//! fixed-point Taylor series.

use num_integer::Integer;
use num_traits::{One, Signed, Zero};

use super::ctx::{Er, R};
use crate::elefun::*;
use crate::int::{Int, shr};
use crate::mpc::*;
use crate::mpf::*;

const F: Rnd = ROUND_FAST;

fn fdiv(a: &Int, b: &Int) -> Int {
    a.div_floor(b)
}

fn fdivi(a: &Int, b: i64) -> Int {
    a.div_floor(&Int::from(b))
}

/// `mpf_ci_si_taylor(x, wp, which)`: 0 gives `Ci(x) - (euler+log(x))`,
/// 1 gives `Si(x)`.
fn mpf_ci_si_taylor(x: &Mpf, wp: i64, which: u8) -> Mpf {
    let x = to_fixed(x, wp);
    let x2 = shr(&-(&x * &x), wp);
    let (mut s, mut t, mut k) = if which == 0 {
        (Int::zero(), Int::one() << wp as usize, 2i64)
    } else {
        (x.clone(), x.clone(), 3i64)
    };
    while !t.is_zero() {
        t = shr(&fdivi(&(&t * &x2), k * (k - 1)), wp);
        s += fdivi(&t, k);
        k += 2;
    }
    from_man_exp(s, -wp, 0, F)
}

/// `mpc_ci_si_taylor(re, im, wp, which)`.
fn mpc_ci_si_taylor(re: &Mpf, im: &Mpf, wp: i64, which: u8) -> R<Mpc> {
    // mpmath only initializes mag from a nonzero mantissa. Nonfinite
    // complex arguments can have two zero mantissas, so reading mag in
    // the range check raises UnboundLocalError, not NotImplementedError.
    let mut mag = if !re.man.is_zero() {
        re.exp.clone() + re.bc
    } else if !im.man.is_zero() {
        im.exp.clone() + im.bc
    } else {
        return Err(crate::mpf::MpError::UnboundLocal(
            "cannot access local variable 'mag' where it is not associated with a value",
        )
        .into());
    };
    if !im.man.is_zero() {
        mag = mag.max(im.exp.clone() + im.bc);
    }
    if mag > 2 || mag < -wp {
        return Err(Er::NotImpl);
    }
    let wp = wp
        + (2 - mag)
            .to_i64()
            .expect("Taylor argument magnitude bounded by precision");
    let zre = to_fixed(re, wp);
    let zim = to_fixed(im, wp);
    let z2re = shr(&(&zim * &zim - &zre * &zre), wp);
    let z2im = shr(&(-2 * &zre * &zim), wp);
    let (mut sre, mut sim, mut tre, mut tim, mut k) = if which == 0 {
        (
            Int::zero(),
            Int::zero(),
            Int::one() << wp as usize,
            Int::zero(),
            2i64,
        )
    } else {
        (zre.clone(), zim.clone(), zre.clone(), zim.clone(), 3i64)
    };
    while tre.abs().max(tim.abs()) > Int::from(2) {
        let f = k * (k - 1);
        let r = shr(&fdivi(&(&tre * &z2re - &tim * &z2im), f), wp);
        let i = shr(&fdivi(&(&tre * &z2im + &tim * &z2re), f), wp);
        tre = r;
        tim = i;
        sre += fdivi(&tre, k);
        sim += fdivi(&tim, k);
        k += 2;
    }
    Ok((from_man_exp(sre, -wp, 0, F), from_man_exp(sim, -wp, 0, F)))
}

/// `mpf_ci_si(x, prec, rnd, which)`: `(Ci(x), Si(x))`, computing only
/// what `which` (0: Ci, 1: Si, 2: both) asks for.
pub(crate) fn mpf_ci_si(
    x: &Mpf,
    prec: i64,
    rnd: Rnd,
    which: u8,
) -> MpResult<(Option<Mpf>, Option<Mpf>)> {
    let mut wp = prec + 20;
    let (sign, man, exp, bc) = (x.sign, &x.man, x.exp.clone(), x.bc);
    let (mut ci, mut si) = (None, None);
    if man.is_zero() {
        if x.is_zero() {
            return Ok((Some(Mpf::ninf()), Some(Mpf::zero())));
        }
        if x.is_nan() {
            return Ok((Some(x.clone()), Some(x.clone())));
        }
        ci = Some(Mpf::zero());
        if which != 0 {
            if x.is_inf() {
                si = Some(mpf_shift(&mpf_pi(prec, rnd), -1));
            }
            if x.is_ninf() {
                si = Some(mpf_neg(
                    &mpf_shift(&mpf_pi(prec, negative_rnd(rnd)), -1),
                    0,
                    F,
                ));
            }
        }
        return Ok((ci, si));
    }
    let mag = exp + bc;
    if mag < -wp {
        if which != 0 {
            si = Some(mpf_perturb(x, 1 - sign, prec, rnd));
        }
        if which != 1 {
            let y = mpf_euler(wp, F);
            let xabs = mpf_abs(x, 0, F);
            ci = Some(mpf_add(&y, &mpf_log(&xabs, wp, F)?, prec, rnd));
        }
        return Ok((ci, si));
    } else if mag > wp {
        if which != 0 {
            let s = if sign == 1 {
                mpf_neg(&mpf_pi(prec, negative_rnd(rnd)), 0, F)
            } else {
                mpf_pi(prec, rnd)
            };
            si = Some(mpf_shift(&s, -1));
        }
        if which != 1 {
            ci = Some(mpf_div(&mpf_sin(x, wp, F), x, prec, rnd)?);
        }
        return Ok((ci, si));
    } else {
        wp += crate::mpf::precision(&mag.abs())?;
    }
    let asymptotic = (&mag - 1).to_f64() > (wp as f64).ln() / 2f64.ln();
    if !asymptotic {
        if which != 0 {
            si = Some(mpf_pos(&mpf_ci_si_taylor(x, wp, 1), prec, rnd));
        }
        if which != 1 {
            let c = mpf_ci_si_taylor(x, wp, 0);
            let c = mpf_add(&c, &mpf_euler(wp, F), wp, F);
            ci = Some(mpf_add(&c, &mpf_log(&mpf_abs(x, 0, F), wp, F)?, prec, rnd));
        }
        return Ok((ci, si));
    }
    let x = mpf_abs(x, 0, F);
    let xf = to_fixed(&x, wp);
    let xr = fdiv(&(Int::one() << (2 * wp) as usize), &xf);
    let mut s1 = Int::one() << wp as usize;
    let mut s2 = xr.clone();
    let mut t = xr.clone();
    let mut k: i64 = 2;
    while !t.is_zero() {
        t = -t;
        t = shr(&(&t * &xr * k), wp);
        k += 1;
        s1 += &t;
        t = shr(&(&t * &xr * k), wp);
        k += 1;
        s2 += &t;
    }
    let s1 = mpf_div(&from_man_exp(s1, -wp, 0, F), &x, wp, F)?;
    let s2 = mpf_div(&from_man_exp(s2, -wp, 0, F), &x, wp, F)?;
    let (cos, sin) = mpf_cos_sin_pair(&x, wp, F);
    if which != 0 {
        let s = mpf_add(&mpf_mul(&cos, &s1, 0, F), &mpf_mul(&sin, &s2, 0, F), wp, F);
        let mut s = mpf_sub(&mpf_shift(&mpf_pi(wp, F), -1), &s, wp, F);
        if sign == 1 {
            s = mpf_neg(&s, 0, F);
        }
        si = Some(mpf_pos(&s, prec, rnd));
    }
    if which != 1 {
        ci = Some(mpf_sub(
            &mpf_mul(&sin, &s1, 0, F),
            &mpf_mul(&cos, &s2, 0, F),
            prec,
            rnd,
        ));
    }
    Ok((ci, si))
}

/// `mpf_ci(x, prec, rnd)`.
pub fn mpf_ci(x: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    if mpf_sign(x) < 0 {
        return Err(MpError::ComplexResult);
    }
    Ok(mpf_ci_si(x, prec, rnd, 0)?.0.unwrap())
}

/// `mpf_si(x, prec, rnd)`.
pub fn mpf_si(x: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    Ok(mpf_ci_si(x, prec, rnd, 1)?.1.unwrap())
}

/// `mpc_ci(z, prec, rnd)`; `NotImplementedError` outside the Taylor
/// series' range.
pub(crate) fn mpc_ci(z: &Mpc, prec: i64, rnd: Rnd) -> R<Mpc> {
    let (re, im) = z;
    if im.is_zero() {
        let ci = mpf_ci_si(re, prec, rnd, 0)?.0.unwrap();
        if mpf_sign(re) < 0 {
            return Ok((ci, mpf_pi(prec, rnd)));
        }
        return Ok((ci, Mpf::zero()));
    }
    let wp = prec + 20;
    let (cre, cim) = mpc_ci_si_taylor(re, im, wp, 0)?;
    let cre = mpf_add(&cre, &mpf_euler(wp, F), wp, F);
    Ok(mpc_add(&(cre, cim), &mpc_log(z, wp, F)?, prec, rnd))
}

/// `mpc_si(z, prec, rnd)`.
pub(crate) fn mpc_si(z: &Mpc, prec: i64, rnd: Rnd) -> R<Mpc> {
    let (re, im) = z;
    if im.is_zero() {
        return Ok((mpf_ci_si(re, prec, rnd, 1)?.1.unwrap(), Mpf::zero()));
    }
    let wp = prec + 20;
    let z = mpc_ci_si_taylor(re, im, wp, 1)?;
    Ok(mpc_pos(&z, prec, rnd))
}

#[cfg(test)]
#[path = "trigint_lib/magnitude_tests.rs"]
mod magnitude_tests;
