//! Ordering and lattice rounding for real algebraic numbers plus ℚπ.

use super::pi_affine::{PiAffine, PiComparisonError, try_refine_pi_bounds};
use crate::real_algebraic::{RealAlg, RootEnclosure};
use num_bigint::BigInt;
use num_rational::BigRational as Q;
use std::cmp::Ordering;
use bela_core::interrupt;

/// An algebraic constant plus a rational multiple of π. Representing the
/// two components separately does not admit arbitrary numeric expressions.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ExactReal {
    constant: AlgebraicConstant,
    pi_coefficient: Q,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum AlgebraicConstant {
    Rational(Q),
    Root(RealAlg),
}

impl AlgebraicConstant {
    // Rational roots are normalized at construction. A nonzero difference
    // of π coefficients cannot be cancelled by algebraic constants, so
    // comparing both components for equality needs no precision budget.
    fn compare(&self, other: &Self) -> bela_core::Result<Ordering> {
        match (self, other) {
            (Self::Rational(a), Self::Rational(b)) => Ok(a.cmp(b)),
            (Self::Root(a), Self::Rational(b)) => a.compare_rational(b),
            (Self::Rational(a), Self::Root(b)) => Ok(b.compare_rational(a)?.reverse()),
            (Self::Root(a), Self::Root(b)) => a.compare(b),
        }
    }

    fn enclosure(&self) -> RootEnclosure {
        match self {
            Self::Rational(q) => RootEnclosure::rational(q.clone()),
            Self::Root(a) => a.enclosure(),
        }
    }
}

/// An order decision exhausted the π precision budget, was interrupted, or
/// encountered an error from an enclosing arithmetic engine.
#[derive(Debug)]
pub enum ExactRealOrderError {
    Pi(PiComparisonError),
    Algebraic(bela_core::Error),
}

impl ExactReal {
    pub fn rational(constant: Q) -> Self {
        Self {
            constant: AlgebraicConstant::Rational(constant),
            pi_coefficient: Q::from_integer(0.into()),
        }
    }

    pub fn algebraic(constant: RealAlg) -> Self {
        if let Some(q) = constant.as_rational() {
            return Self::rational(q.clone());
        }
        Self {
            constant: AlgebraicConstant::Root(constant),
            pi_coefficient: Q::from_integer(0.into()),
        }
    }

    /// The exact rational value, if both the π coefficient and the
    /// irrational part vanish.
    pub fn as_rational(&self) -> Option<&Q> {
        if self.pi_coefficient != Q::from_integer(0.into()) {
            return None;
        }
        match &self.constant {
            AlgebraicConstant::Rational(q) => Some(q),
            AlgebraicConstant::Root(_) => None,
        }
    }

    /// Add a rational multiple of π without approximating either part.
    pub fn shift_pi(mut self, coefficient: Q) -> Self {
        self.pi_coefficient += coefficient;
        self
    }

    /// Compare by exact constant ordering if the π terms cancel. Otherwise,
    /// refine rational enclosures until they separate, or refuse at the cap.
    pub fn compare(
        &self,
        other: &Self,
        max_pi_bits: Option<u32>,
    ) -> Result<Ordering, ExactRealOrderError> {
        let scale = &self.pi_coefficient - &other.pi_coefficient;
        let zero = Q::from_integer(0.into());
        let scale_order = scale.cmp(&zero);
        if scale_order.is_eq() {
            return self
                .constant
                .compare(&other.constant)
                .map_err(ExactRealOrderError::Algebraic);
        }
        let interrupted = || interrupt::check().is_err();
        if let (AlgebraicConstant::Rational(a), AlgebraicConstant::Rational(b)) =
            (&self.constant, &other.constant)
        {
            let left = PiAffine::new(a - b, scale);
            let right = PiAffine::new(zero.clone(), zero);
            return left
                .compare(&right, max_pi_bits, interrupted)
                .map_err(ExactRealOrderError::Pi);
        }

        refine_mixed_interval(
            self.constant.enclosure(),
            other.constant.enclosure(),
            &scale,
            max_pi_bits,
            |lo, hi| {
                // The difference is nonzero: a nonzero rational multiple
                // of π cannot equal a difference of algebraic numbers.
                if lo >= zero {
                    Some(Ordering::Greater)
                } else if hi <= zero {
                    Some(Ordering::Less)
                } else {
                    None
                }
            },
        )
    }

    /// Exact floor and ceiling for integer projection. A nonzero π
    /// coefficient makes the endpoint transcendental, hence nonintegral.
    pub fn floor_ceil(
        &self,
        max_pi_bits: Option<u32>,
    ) -> Result<(BigInt, BigInt), ExactRealOrderError> {
        if let AlgebraicConstant::Rational(q) = &self.constant {
            return PiAffine::new(q.clone(), self.pi_coefficient.clone())
                .floor_ceil(max_pi_bits, || interrupt::check().is_err())
                .map_err(ExactRealOrderError::Pi);
        }
        let zero = Q::from_integer(0.into());
        if self.pi_coefficient == zero
            && let AlgebraicConstant::Root(root) = &self.constant
        {
            return root.floor_ceil().map_err(ExactRealOrderError::Algebraic);
        }
        let one = BigInt::from(1);
        refine_mixed_interval(
            self.constant.enclosure(),
            RootEnclosure::rational(zero),
            &self.pi_coefficient,
            max_pi_bits,
            |lo, hi| {
                let lo_floor = lo.floor().to_integer();
                // An integral upper enclosure endpoint is strictly larger
                // than the actual endpoint and cannot be its floor.
                let hi_floor = hi.ceil().to_integer() - &one;
                (lo_floor == hi_floor).then(|| (lo_floor, hi_floor + &one))
            },
        )
    }
}

// Refine an enclosure of a - b + scale*π for nonzero scale.
fn refine_mixed_interval<T>(
    mut a: RootEnclosure,
    mut b: RootEnclosure,
    scale: &Q,
    max_pi_bits: Option<u32>,
    mut decide: impl FnMut(Q, Q) -> Option<T>,
) -> Result<T, ExactRealOrderError> {
    let scale_is_negative = scale < &Q::from_integer(0.into());
    let interrupted = || interrupt::check().is_err();
    try_refine_pi_bounds(max_pi_bits, interrupted, |pi_lo, pi_hi| {
        let (pi_lo, pi_hi) = if scale_is_negative {
            (pi_hi, pi_lo)
        } else {
            (pi_lo, pi_hi)
        };
        let (pi_lo, pi_hi) = (scale * pi_lo, scale * pi_hi);
        let pi_width = &pi_hi - &pi_lo;
        loop {
            if interrupted() {
                return Err(PiComparisonError::Interrupted);
            }
            let ((a_lo, a_hi), (b_lo, b_hi)) = (a.bounds(), b.bounds());
            let (lo, hi) = (a_lo - b_hi, a_hi - b_lo);
            if let Some(result) = decide(&lo + &pi_lo, &hi + &pi_hi) {
                return Ok(Some(result));
            }
            // Do not spend π precision while the algebraic terms are the
            // main source of width.
            if hi - lo <= pi_width {
                return Ok(None);
            }
            a.refine();
            b.refine();
        }
    })
    .map_err(ExactRealOrderError::Pi)
}

#[cfg(test)]
mod tests;
