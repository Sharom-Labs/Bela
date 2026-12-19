//! Exact dyadic arithmetic for the Rouché certificate. Denominators are
//! powers of two, so normalization needs trailing-zero removal, not a GCD.
#[allow(unused_imports)]
use crate::prelude::*;

use std::cmp::Ordering;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{Signed, Zero};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Dyadic {
    numer: BigInt,
    shift: usize,
}

impl Dyadic {
    fn new(mut numer: BigInt, mut shift: usize) -> Self {
        if numer.is_zero() {
            shift = 0;
        } else if shift != 0 {
            let zeros = numer.trailing_zeros().unwrap_or(0).min(shift as u64) as usize;
            numer >>= zeros;
            shift -= zeros;
        }
        Self { numer, shift }
    }

    pub(super) fn from_rational(q: &BigRational) -> Option<Self> {
        if !q.denom().is_positive() {
            return None;
        }
        let zeros = q.denom().trailing_zeros()?;
        if q.denom().bits() != zeros + 1 {
            return None;
        }
        Some(Self::new(q.numer().clone(), usize::try_from(zeros).ok()?))
    }

    pub(super) fn integer(n: BigInt) -> Self {
        Self::new(n, 0)
    }

    pub(super) fn zero() -> Self {
        Self::integer(BigInt::zero())
    }

    pub(super) fn abs(&self) -> Self {
        Self {
            numer: self.numer.abs(),
            shift: self.shift,
        }
    }

    pub(super) fn add(&self, other: &Self) -> Self {
        if self.shift >= other.shift {
            Self::new(
                &self.numer + (&other.numer << (self.shift - other.shift)),
                self.shift,
            )
        } else {
            Self::new(
                (&self.numer << (other.shift - self.shift)) + &other.numer,
                other.shift,
            )
        }
    }

    pub(super) fn sub(&self, other: &Self) -> Self {
        if self.shift >= other.shift {
            Self::new(
                &self.numer - (&other.numer << (self.shift - other.shift)),
                self.shift,
            )
        } else {
            Self::new(
                (&self.numer << (other.shift - self.shift)) - &other.numer,
                other.shift,
            )
        }
    }

    pub(super) fn mul(&self, other: &Self) -> Self {
        Self::new(&self.numer * &other.numer, self.shift + other.shift)
    }
}

impl Ord for Dyadic {
    fn cmp(&self, other: &Self) -> Ordering {
        if self.shift >= other.shift {
            self.numer
                .cmp(&(&other.numer << (self.shift - other.shift)))
        } else {
            (&self.numer << (other.shift - self.shift)).cmp(&other.numer)
        }
    }
}

impl PartialOrd for Dyadic {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[cfg(test)]
#[path = "dyadic/tests.rs"]
mod tests;
