//! Numeric-only real/complex values and mpmath context wrapping.

use crate::mpc::{self as mc, Mpc};
use crate::mpf::{self as mp, MpError, MpResult, Mpf, Rnd};

const RND: Rnd = Rnd::Nearest;

/// The value of an mpmath number: `mpf` or `mpc`.
#[derive(Clone, Debug)]
pub enum MpNum {
    R(Mpf),
    C(Mpc),
}

impl MpNum {
    pub fn is_zero(&self) -> bool {
        match self {
            MpNum::R(m) => *m == Mpf::zero(),
            MpNum::C((a, b)) => *a == Mpf::zero() && *b == Mpf::zero(),
        }
    }

    /// `+x` at the working precision.
    pub fn pos(&self, prec: i64) -> MpNum {
        match self {
            MpNum::R(m) => MpNum::R(mp::mpf_pos(m, prec, RND)),
            MpNum::C(z) => MpNum::C(mc::mpc_pos(z, prec, RND)),
        }
    }

    /// `ctx.one / x`.
    pub fn recip(&self, prec: i64) -> MpResult<MpNum> {
        Ok(match self {
            MpNum::R(m) => MpNum::R(mp::mpf_div(&Mpf::one(), m, prec, RND)?),
            MpNum::C(z) => MpNum::C(mc::mpc_mpf_div(&Mpf::one(), z, prec, RND)?),
        })
    }
}

/// A libmp function wrapped as mpmath's context functions are
/// (`_wrap_libmp_function`): real arguments use the real function, which
/// may hand over to the complex one on `ComplexResult`.
pub fn wrapped(
    x: &MpNum,
    prec: i64,
    fr: impl Fn(&Mpf, i64, Rnd) -> MpResult<Mpf>,
    fc: impl Fn(&Mpc, i64, Rnd) -> MpResult<Mpc>,
) -> MpResult<MpNum> {
    match x {
        MpNum::R(m) => match fr(m, prec, RND) {
            Ok(v) => Ok(MpNum::R(v)),
            Err(MpError::ComplexResult) => Ok(MpNum::C(fc(&(m.clone(), Mpf::zero()), prec, RND)?)),
            Err(e) => Err(e),
        },
        MpNum::C(z) => Ok(MpNum::C(fc(z, prec, RND)?)),
    }
}

#[cfg(test)]
#[path = "num/tests.rs"]
mod tests;
