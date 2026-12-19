//! A small complex-number helper over bela-mp's `mpc` functions at a fixed
//! working precision, for the mpmath ports of this module.

use crate::mpc::{self as mc, Mpc};
use crate::mpf::{self as mp, MpResult, Mpf, Rnd};
use num_bigint::BigInt;

const RND: Rnd = Rnd::Nearest;

/// A complex number, with the working precision of its operations.
#[derive(Clone, Debug)]
pub struct C {
    pub z: Mpc,
    pub wp: i64,
}

impl C {
    pub fn new(z: Mpc, wp: i64) -> C {
        C { z, wp }
    }

    pub fn real(m: Mpf, wp: i64) -> C {
        C::new((m, Mpf::zero()), wp)
    }

    pub fn int(n: i64, wp: i64) -> C {
        C::real(mp::from_int(BigInt::from(n), wp, RND), wp)
    }

    pub fn rat(p: &BigInt, q: &BigInt, wp: i64) -> MpResult<C> {
        Ok(C::real(mp::from_rational(p, q, wp, RND)?, wp))
    }

    fn of(&self, z: Mpc) -> C {
        C::new(z, self.wp)
    }

    pub fn add(&self, o: &C) -> C {
        self.of(mc::mpc_add(&self.z, &o.z, self.wp, RND))
    }

    pub fn sub(&self, o: &C) -> C {
        self.of(mc::mpc_sub(&self.z, &o.z, self.wp, RND))
    }

    pub fn mul(&self, o: &C) -> C {
        self.of(mc::mpc_mul(&self.z, &o.z, self.wp, RND))
    }

    pub fn div(&self, o: &C) -> MpResult<C> {
        Ok(self.of(mc::mpc_div(&self.z, &o.z, self.wp, RND)?))
    }

    pub fn neg(&self) -> C {
        self.of(mc::mpc_neg(&self.z, self.wp, RND))
    }

    pub fn mul_int(&self, n: i64) -> C {
        self.of(mc::mpc_mul_int(&self.z, &BigInt::from(n), self.wp, RND))
    }

    pub fn shift(&self, n: i64) -> C {
        self.of(mc::mpc_shift(&self.z, n))
    }

    /// `self**w` (principal branch).
    pub fn pow(&self, w: &C) -> MpResult<C> {
        if w.is_real() {
            if let Some(n) = w.as_int() {
                return Ok(self.of(mc::mpc_pow_int(&self.z, &n, self.wp, RND)?));
            }
            if self.is_real() && self.z.0.sign == 0 {
                let v = crate::elefun::mpf_pow(&self.z.0, &w.z.0, self.wp, RND)?;
                return Ok(C::real(v, self.wp));
            }
        }
        Ok(self.of(mc::mpc_pow(&self.z, &w.z, self.wp, RND)?))
    }

    pub fn sin_pi(&self) -> C {
        self.of(mc::mpc_sin_pi(&self.z, self.wp, RND))
    }

    pub fn cos_pi(&self) -> C {
        self.of(mc::mpc_cos_pi(&self.z, self.wp, RND))
    }

    pub fn is_real(&self) -> bool {
        self.z.1.is_zero()
    }

    pub fn is_zero(&self) -> bool {
        self.z.0.is_zero() && self.z.1.is_zero()
    }

    /// The integer value, if `self` is a real integer.
    pub fn as_int(&self) -> Option<BigInt> {
        if !self.is_real() {
            return None;
        }
        let m = &self.z.0;
        if m.is_zero() {
            return Some(BigInt::from(0));
        }
        if m.is_nan() || m.is_inf() || m.exp.clone() < 0 {
            return None;
        }
        mp::to_int(m, None).ok()
    }

    /// `ctx.mag(self)`: an upper bound of `log2(abs(self))`.
    pub fn mag(&self) -> crate::exponent::Exponent {
        let f = |m: &Mpf| {
            if m.is_zero() {
                crate::exponent::Exponent::from(i64::MIN / 4)
            } else {
                m.exp.clone() + m.bc
            }
        };
        f(&self.z.0).max(f(&self.z.1))
    }

    pub fn re(&self) -> &Mpf {
        &self.z.0
    }

    /// At another working precision.
    pub fn at(&self, wp: i64) -> C {
        C::new(self.z.clone(), wp)
    }
}
