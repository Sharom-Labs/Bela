//! Elementary functions with unbounded result exponents.
//!
//! Precision remains bounded by available memory; it is not an exponent.
use super::*;
use crate::elefun::{
    self as kernel, LOG_AGM_MAG_PREC_RATIO, LOG_TAYLOR_PREC, exp_basecase, ln2_fixed, log_agm,
    log_taylor_cached,
};
use crate::int::lshift;

use crate::mpf::precision;

pub fn mpf_log(x: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    if x.man.is_zero() {
        if *x == Mpf::zero() {
            return Ok(Mpf::ninf());
        }
        if x.is_inf() || x.is_nan() {
            return Ok(x.clone());
        }
    }
    if x.sign == 1 {
        return Err(MpError::ComplexResult);
    }
    let mut wp = prec + 20;
    let (man, exp, bc) = (&x.man, &x.exp, x.bc);
    if man.is_one() {
        if exp == &Exponent::ZERO {
            return Ok(Mpf::zero());
        }
        return Ok(from_man_exp(exp.to_big() * ln2_fixed(wp), -wp, prec, rnd));
    }
    let mag = exp + bc;
    let abs_mag = mag.abs();
    if abs_mag <= 1 {
        let am = abs_mag.to_i64().expect("magnitude <= 1");
        let tsign = (1 - am) as u8;
        let tman = if tsign == 1 {
            shl(&Int::one(), bc) - man
        } else {
            man - shl(&Int::one(), bc - 1)
        };
        let tbc = bitcount(&tman);
        let cancellation = bc - tbc;
        if cancellation > wp {
            let t = normalize(tsign, tman, am - bc, tbc, tbc, Rnd::Nearest);
            return mpf_perturb(&t, tsign, prec, rnd);
        }
        wp += cancellation;
    }
    if abs_mag > 10000 && bitcount(&abs_mag.to_big()) > wp {
        return Ok(from_man_exp(exp.to_big() * ln2_fixed(wp), -wp, prec, rnd));
    }
    let m = if wp <= LOG_TAYLOR_PREC {
        let mut m = log_taylor_cached(&lshift(man, wp - bc), wp);
        if mag != 0 {
            m += mag.to_big() * ln2_fixed(wp);
        }
        m
    } else {
        let optimal_mag = (-wp).div_euclid(LOG_AGM_MAG_PREC_RATIO);
        let n = optimal_mag - mag;
        let x = mpf_shift(x, n.clone());
        wp += -optimal_mag;
        let mut m = -log_agm(&to_fixed(&x, wp)?, wp);
        m -= n.to_big() * ln2_fixed(wp);
        m
    };
    Ok(from_man_exp(m, -wp, prec, rnd))
}

pub fn mpf_exp(x: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    if !x.man.is_zero() {
        let mag = &x.exp + x.bc;
        let wp = prec + 14;
        let man = if x.sign == 1 {
            -x.man.clone()
        } else {
            x.man.clone()
        };
        if prec > 600 && x.exp >= 0 {
            let extra = precision(&mag)?;
            let e = from_legacy(kernel::mpf_e(wp + (1.45 * extra as f64) as i64, ROUND_FAST));
            return mpf_pow_int(&e, &left_shift(&man, &x.exp)?, prec, rnd);
        }
        if mag < -wp {
            return mpf_perturb(&Mpf::one(), x.sign, prec, rnd);
        }
        let (t, n) = if mag > 1 {
            let wpmod = precision(&(wp + &mag))?;
            let offset = &x.exp + wpmod;
            let t = if offset >= 0 {
                left_shift(&man, &offset)?
            } else {
                right_shift(&man, &-offset)
            };
            let lg2 = ln2_fixed(wpmod);
            let (n, t) = t.div_mod_floor(&lg2);
            (shr(&t, precision(&mag)?), Exponent::from(n))
        } else {
            (to_fixed(x, wp)?, Exponent::ZERO)
        };
        return Ok(from_man_exp(exp_basecase(&t, wp), n - wp, prec, rnd));
    }
    if x.exp == 0 {
        return Ok(Mpf::one());
    }
    if x.is_ninf() {
        return Ok(Mpf::zero());
    }
    Ok(x.clone())
}

pub fn mpf_pow(s: &Mpf, t: &Mpf, prec: i64, rnd: Rnd) -> MpResult<Mpf> {
    if s.sign == 1 && t.exp < 0 {
        return Err(MpError::ComplexResult);
    }
    if t.exp >= 0 {
        return mpf_pow_int(s, &to_int(t, None)?, prec, rnd);
    }
    if t.exp == -1 {
        if t.man.is_one() {
            if t.sign == 1 {
                let r = mpf_sqrt(s, prec + 10, reciprocal_rnd(rnd))?;
                return mpf_div(&Mpf::one(), &r, prec, rnd);
            }
            return mpf_sqrt(s, prec, rnd);
        }
        let r = mpf_sqrt(
            s,
            prec + 10,
            if t.sign == 1 {
                reciprocal_rnd(rnd)
            } else {
                rnd
            },
        )?;
        return mpf_pow_int(
            &r,
            &if t.sign == 1 {
                -t.man.clone()
            } else {
                t.man.clone()
            },
            prec,
            rnd,
        );
    }
    let log = mpf_log(s, prec + 10, rnd)?;
    mpf_exp(&mpf_mul(t, &log, 0, ROUND_FAST), prec, rnd)
}
