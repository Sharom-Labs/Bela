//! Arbitrary-size binary exponents, with an allocation-free machine-word path.
//!
//! A finite-precision mantissa does not bound its exponent: exp(erfi(50))
//! already requires an exponent with more than a thousand decimal digits.

mod ops;

use crate::int::Int;
use num_traits::{Signed, ToPrimitive};
use std::{cmp::Ordering, fmt, sync::Arc};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Repr {
    Small(i64),
    Big(Arc<Int>),
}

/// An integer exponent. Big representations are always outside i64's range.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Exponent(Repr);

impl Exponent {
    pub const ZERO: Self = Self(Repr::Small(0));
    pub const ONE: Self = Self(Repr::Small(1));

    pub fn to_big(&self) -> Int {
        match &self.0 {
            Repr::Small(n) => Int::from(*n),
            Repr::Big(n) => (**n).clone(),
        }
    }

    pub fn to_i64(&self) -> Option<i64> {
        match &self.0 {
            Repr::Small(n) => Some(*n),
            Repr::Big(_) => None,
        }
    }

    pub fn to_usize(&self) -> Option<usize> {
        match &self.0 {
            Repr::Small(n) => usize::try_from(*n).ok(),
            Repr::Big(n) => n.to_usize(),
        }
    }

    pub fn to_f64(&self) -> f64 {
        match &self.0 {
            Repr::Small(n) => *n as f64,
            Repr::Big(n) => n.to_f64().unwrap_or_else(|| {
                if n.is_negative() {
                    f64::NEG_INFINITY
                } else {
                    f64::INFINITY
                }
            }),
        }
    }

    pub fn is_zero(&self) -> bool {
        matches!(self.0, Repr::Small(0))
    }

    pub fn is_negative(&self) -> bool {
        match &self.0 {
            Repr::Small(n) => *n < 0,
            Repr::Big(n) => n.is_negative(),
        }
    }

    pub fn abs(&self) -> Self {
        if self.is_negative() {
            -self
        } else {
            self.clone()
        }
    }

    pub fn div_euclid(&self, divisor: i64) -> Self {
        if let Some(n) = self.to_i64().and_then(|n| n.checked_div_euclid(divisor)) {
            return n.into();
        }
        let (q, r) = num_integer::Integer::div_rem(&self.to_big(), &Int::from(divisor));
        if r.is_negative() {
            Self::from(if divisor > 0 { q - 1 } else { q + 1 })
        } else {
            Self::from(q)
        }
    }

    /// The bounded remainder does not require narrowing the exponent.
    pub fn rem_euclid(&self, divisor: i64) -> i64 {
        if let Some(n) = self.to_i64().and_then(|n| n.checked_rem_euclid(divisor)) {
            return n;
        }
        num_integer::Integer::mod_floor(&self.to_big(), &Int::from(divisor).abs())
            .to_i64()
            .expect("remainder is smaller than the machine-word divisor")
    }
}

impl Default for Exponent {
    fn default() -> Self {
        Self::ZERO
    }
}
impl From<i64> for Exponent {
    fn from(n: i64) -> Self {
        Self(Repr::Small(n))
    }
}
impl From<i32> for Exponent {
    fn from(n: i32) -> Self {
        i64::from(n).into()
    }
}
impl From<u32> for Exponent {
    fn from(n: u32) -> Self {
        i64::from(n).into()
    }
}
impl From<usize> for Exponent {
    fn from(n: usize) -> Self {
        Self::from(Int::from(n))
    }
}
impl From<Int> for Exponent {
    fn from(n: Int) -> Self {
        match n.to_i64() {
            Some(n) => n.into(),
            None => Self(Repr::Big(Arc::new(n))),
        }
    }
}
impl From<Exponent> for Int {
    fn from(n: Exponent) -> Self {
        n.to_big()
    }
}

impl Ord for Exponent {
    fn cmp(&self, other: &Self) -> Ordering {
        match (&self.0, &other.0) {
            (Repr::Small(a), Repr::Small(b)) => a.cmp(b),
            (Repr::Big(a), Repr::Big(b)) => a.cmp(b),
            (Repr::Big(a), Repr::Small(_)) => {
                if a.is_negative() {
                    Ordering::Less
                } else {
                    Ordering::Greater
                }
            }
            (Repr::Small(_), Repr::Big(b)) => {
                if b.is_negative() {
                    Ordering::Greater
                } else {
                    Ordering::Less
                }
            }
        }
    }
}
impl PartialOrd for Exponent {
    fn partial_cmp(&self, b: &Self) -> Option<Ordering> {
        Some(self.cmp(b))
    }
}
impl PartialEq<i64> for Exponent {
    fn eq(&self, b: &i64) -> bool {
        self.to_i64() == Some(*b)
    }
}
impl PartialOrd<i64> for Exponent {
    fn partial_cmp(&self, b: &i64) -> Option<Ordering> {
        Some(self.cmp(&Self::from(*b)))
    }
}
impl PartialEq<Exponent> for i64 {
    fn eq(&self, b: &Exponent) -> bool {
        b == self
    }
}
impl PartialOrd<Exponent> for i64 {
    fn partial_cmp(&self, b: &Exponent) -> Option<Ordering> {
        Some(Exponent::from(*self).cmp(b))
    }
}
impl fmt::Display for Exponent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Repr::Small(n) => n.fmt(f),
            Repr::Big(n) => n.fmt(f),
        }
    }
}

#[cfg(test)]
#[path = "exponent/tests.rs"]
mod tests;
