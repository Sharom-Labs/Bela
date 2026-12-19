//! mpmath's `mpf` and `mpc` numbers with its arithmetic at a working
//! precision (round to nearest), as `findroot` computes with them.
#[allow(unused_imports)]
use crate::prelude::*;

use bela_mp::mpc::{self as mc, Mpc};
use bela_mp::mpf::{self as mp, Mpf, Rnd};

use crate::error::{Error, Result};

const N: Rnd = Rnd::Nearest;

/// An mpmath number: `mpf` or `mpc`.
#[derive(Clone, Debug, PartialEq)]
pub enum MpN {
    R(Mpf),
    C(Mpc),
}

fn zdiv() -> Error {
    Error::ZeroDivision("division by zero".into())
}

impl MpN {
    pub fn from_int(n: i64, prec: i64) -> MpN {
        MpN::R(mp::from_int(n, prec, N))
    }

    pub fn is_zero(&self) -> bool {
        match self {
            MpN::R(x) => x.is_zero(),
            MpN::C((a, b)) => a.is_zero() && b.is_zero(),
        }
    }

    pub fn is_complex(&self) -> bool {
        matches!(self, MpN::C(_))
    }

    pub fn add(&self, o: &MpN, prec: i64) -> MpN {
        match (self, o) {
            (MpN::R(a), MpN::R(b)) => MpN::R(mp::mpf_add(a, b, prec, N)),
            (MpN::C(z), MpN::R(x)) | (MpN::R(x), MpN::C(z)) => {
                MpN::C(mc::mpc_add_mpf(z, x, prec, N))
            }
            (MpN::C(z), MpN::C(w)) => MpN::C(mc::mpc_add(z, w, prec, N)),
        }
    }

    pub fn neg(&self, prec: i64) -> MpN {
        match self {
            MpN::R(a) => MpN::R(mp::mpf_neg(a, prec, N)),
            MpN::C(z) => MpN::C(mc::mpc_neg(z, prec, N)),
        }
    }

    pub fn sub(&self, o: &MpN, prec: i64) -> MpN {
        match (self, o) {
            (MpN::R(a), MpN::R(b)) => MpN::R(mp::mpf_sub(a, b, prec, N)),
            (MpN::C(z), MpN::R(x)) => MpN::C(mc::mpc_sub_mpf(z, x, prec, N)),
            // `mpc.__rsub__`: `t - s` as `-(s - t)` with `t` an mpf.
            (MpN::R(x), MpN::C(z)) => MpN::C(mc::mpc_neg(&mc::mpc_sub_mpf(z, x, prec, N), prec, N)),
            (MpN::C(z), MpN::C(w)) => MpN::C(mc::mpc_sub(z, w, prec, N)),
        }
    }

    pub fn mul(&self, o: &MpN, prec: i64) -> MpN {
        match (self, o) {
            (MpN::R(a), MpN::R(b)) => MpN::R(mp::mpf_mul(a, b, prec, N)),
            (MpN::C(z), MpN::R(x)) | (MpN::R(x), MpN::C(z)) => {
                MpN::C(mc::mpc_mul_mpf(z, x, prec, N))
            }
            (MpN::C(z), MpN::C(w)) => MpN::C(mc::mpc_mul(z, w, prec, N)),
        }
    }

    pub fn div(&self, o: &MpN, prec: i64) -> Result<MpN> {
        if o.is_zero() {
            return Err(zdiv());
        }
        Ok(match (self, o) {
            (MpN::R(a), MpN::R(b)) => MpN::R(mp::mpf_div(a, b, prec, N).map_err(|_| zdiv())?),
            (MpN::C(z), MpN::R(x)) => MpN::C(mc::mpc_div_mpf(z, x, prec, N).map_err(|_| zdiv())?),
            (MpN::R(x), MpN::C(z)) => MpN::C(mc::mpc_mpf_div(x, z, prec, N).map_err(|_| zdiv())?),
            (MpN::C(z), MpN::C(w)) => MpN::C(mc::mpc_div(z, w, prec, N).map_err(|_| zdiv())?),
        })
    }

    /// `abs(x)`.
    pub fn abs(&self, prec: i64) -> Mpf {
        match self {
            MpN::R(a) => mp::mpf_abs(a, prec, N),
            MpN::C(z) => mc::mpc_abs(z, prec, N).unwrap_or_else(|_| Mpf::nan()),
        }
    }
}

/// `max(x, y)` for mpf (the first on ties, as Python's `max`).
pub fn max<'a>(x: &'a Mpf, y: &'a Mpf) -> &'a Mpf {
    if mp::mpf_cmp(y, x) == 1 { y } else { x }
}

/// `2**e`.
pub fn pow2(e: i64) -> Mpf {
    mp::mpf_shift(&Mpf::one(), e)
}
