//! Raw binary arithmetic with unbounded exponents and bounded mantissas.
//! The public compatibility entry points are in `crate::mpf`.

use crate::exponent::Exponent;
use crate::int::{Int, bitcount, isqrt, shl, shr, shr_ceil, sqrtrem, trailing};
pub use crate::mpf::{MpError, MpResult, ROUND_FAST, Rnd};
use num_integer::Integer;
use num_traits::{One, Signed, ToPrimitive, Zero};

// Materializing an exponent as an integer shift is distinct from storing it.
// Match the backend's practical allocation ceiling rather than narrowing it.
fn left_shift(x: &Int, n: &Exponent) -> MpResult<Int> {
    crate::int::try_shl(x, n.clone())
}

fn right_shift(x: &Int, n: &Exponent) -> Int {
    if n > &Exponent::from(bitcount(x)) {
        return if x.is_negative() {
            -Int::one()
        } else {
            Int::zero()
        };
    }
    shr(x, n.to_i64().expect("shift bounded by mantissa bit count"))
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Mpf {
    pub sign: u8,
    pub man: Int,
    pub exp: Exponent,
    pub bc: i64,
}

fn from_legacy(v: crate::mpf::Mpf) -> Mpf {
    v
}

impl Mpf {
    pub fn new(sign: u8, man: Int, exp: impl Into<Exponent>, bc: i64) -> Mpf {
        Mpf {
            sign,
            man,
            exp: exp.into(),
            bc,
        }
    }
    fn special(sign: u8, exp: i64, bc: i64) -> Mpf {
        Self::new(sign, Int::zero(), exp, bc)
    }
    pub fn zero() -> Mpf {
        Mpf::special(0, 0, 0)
    }
    pub fn nzero() -> Mpf {
        Mpf::special(1, 0, 0)
    }
    pub fn one() -> Mpf {
        Mpf::new(0, Int::one(), 0, 1)
    }
    pub fn none() -> Mpf {
        Mpf::new(1, Int::one(), 0, 1)
    }
    pub fn two() -> Mpf {
        Mpf::new(0, Int::one(), 1, 1)
    }
    pub fn ten() -> Mpf {
        Mpf::new(0, Int::from(5), 1, 3)
    }
    pub fn half() -> Mpf {
        Mpf::new(0, Int::one(), -1, 1)
    }
    pub fn nan() -> Mpf {
        Mpf::special(0, -123, -1)
    }
    pub fn inf() -> Mpf {
        Mpf::special(0, -456, -2)
    }
    pub fn ninf() -> Mpf {
        Mpf::special(1, -789, -3)
    }

    pub fn is_zero(&self) -> bool {
        *self == Mpf::zero()
    }
    pub fn is_nan(&self) -> bool {
        *self == Mpf::nan()
    }
    pub fn is_inf(&self) -> bool {
        *self == Mpf::inf()
    }
    pub fn is_ninf(&self) -> bool {
        *self == Mpf::ninf()
    }
    /// `(not man) and exp`: nan or an infinity.
    pub fn is_special(&self) -> bool {
        self.man.is_zero() && self.exp != 0
    }
}

include!("round.rs");
include!("convert.rs");
include!("compare.rs");
include!("add.rs");
include!("multiply.rs");
include!("power.rs");
include!("sqrt.rs");
include!("precision.rs");
include!("radix.rs");

#[cfg(test)]
mod tests;

mod elementary;
pub use elementary::{mpf_exp, mpf_log, mpf_pow};
