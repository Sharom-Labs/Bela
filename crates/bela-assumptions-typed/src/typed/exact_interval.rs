//! A nonempty interval with exact, possibly irrational endpoints.

use super::{Bound, ExactReal, ExactRealOrderError, IntegerSet, Part, RealSet};
use num_rational::BigRational as Q;
use std::cmp::Ordering::{self, Equal, Greater, Less};
use bela_core::interrupt;

pub type ExactBound = Bound<ExactReal>;

/// The first nonrational interval building block. Ordinary rational `RealSet`
/// normalization is unaffected by this type.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ExactInterval {
    lo: ExactBound,
    hi: ExactBound,
}

impl ExactInterval {
    /// Return `None` only for an empty interval, not for a comparison that
    /// exceeded its budget. Infinities are not members.
    pub fn new(
        lo: ExactBound,
        hi: ExactBound,
        max_pi_bits: Option<u32>,
    ) -> Result<Option<Self>, ExactRealOrderError> {
        let order = compare_coordinates(&lo, &hi, max_pi_bits)?;
        let nonempty = order == Less || (order == Equal && lo.closed() && hi.closed());
        Ok(nonempty.then_some(Self { lo, hi }))
    }

    /// This hull does not need a new comparison: the caller's normalization
    /// already proved that the first part precedes the last part.
    pub(super) fn hull_from_ordered(first: &Self, last: &Self) -> Self {
        Self {
            lo: first.lo.clone(),
            hi: last.hi.clone(),
        }
    }

    pub(super) fn bounds(&self) -> (&ExactBound, &ExactBound) {
        (&self.lo, &self.hi)
    }

    /// Test exact membership, including equality at a closed endpoint.
    pub fn contains(
        &self,
        value: &ExactReal,
        max_pi_bits: Option<u32>,
    ) -> Result<bool, ExactRealOrderError> {
        for (bound, lower) in [(&self.lo, true), (&self.hi, false)] {
            if let Some(endpoint) = bound.coordinate() {
                let order = if lower {
                    endpoint.compare(value, max_pi_bits)?
                } else {
                    value.compare(endpoint, max_pi_bits)?
                };
                if order == Greater || (order == Equal && !bound.closed()) {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    /// Intersect intervals. If coordinates coincide, an open endpoint
    /// wins because the point must be included by both inputs.
    pub fn meet(
        &self,
        other: &Self,
        max_pi_bits: Option<u32>,
    ) -> Result<Option<Self>, ExactRealOrderError> {
        let lo = match compare_coordinates(&self.lo, &other.lo, max_pi_bits)? {
            Greater => &self.lo,
            Less => &other.lo,
            Equal if !self.lo.closed() => &self.lo,
            Equal => &other.lo,
        };
        let hi = match compare_coordinates(&self.hi, &other.hi, max_pi_bits)? {
            Less => &self.hi,
            Greater => &other.hi,
            Equal if !self.hi.closed() => &self.hi,
            Equal => &other.hi,
        };
        Self::new(lo.clone(), hi.clone(), max_pi_bits)
    }

    /// A certified member, preferring a dyadic in the interior when it
    /// exists. A closed singleton keeps its exact endpoint, which may not
    /// be rational. Exhausting the π budget returns an error, not a guess.
    pub fn witness(&self, max_pi_bits: Option<u32>) -> Result<ExactReal, ExactRealOrderError> {
        let (lo, hi) = match (self.lo.coordinate(), self.hi.coordinate()) {
            (None, None) => return Ok(ExactReal::rational(Q::from_integer(0.into()))),
            (Some(lo), None) => {
                return Ok(ExactReal::rational(Q::from_integer(
                    lo.floor_ceil(max_pi_bits)?.1 + 1,
                )));
            }
            (None, Some(hi)) => {
                return Ok(ExactReal::rational(Q::from_integer(
                    hi.floor_ceil(max_pi_bits)?.0 - 1,
                )));
            }
            (Some(lo), Some(hi)) => (lo, hi),
        };
        if self.lo.closed() && self.hi.closed() && lo.compare(hi, max_pi_bits)? == Equal {
            return Ok(lo.clone());
        }
        // Bracket both endpoints by integers first. Until a midpoint lands
        // strictly inside, bisection preserves the bracket and halves its
        // width. Rational midpoints avoid approximating either endpoint.
        let mut left = Q::from_integer(lo.floor_ceil(max_pi_bits)?.0);
        let mut right = Q::from_integer(hi.floor_ceil(max_pi_bits)?.1);
        let two = Q::from_integer(2.into());
        loop {
            interrupt::check().map_err(ExactRealOrderError::Algebraic)?;
            let mid = (&left + &right) / &two;
            let candidate = ExactReal::rational(mid.clone());
            if candidate.compare(lo, max_pi_bits)? != Greater {
                left = mid;
            } else if candidate.compare(hi, max_pi_bits)? != Less {
                right = mid;
            } else {
                return Ok(candidate);
            }
        }
    }

    /// Project inward onto the integer lattice. Exclude an open endpoint
    /// itself if it is an integer; an open irrational bound needs no such
    /// adjustment. An undecided rounding is not a contradiction.
    pub fn integer_points(
        &self,
        max_pi_bits: Option<u32>,
    ) -> Result<Option<IntegerSet>, ExactRealOrderError> {
        let (lo, hi) = self.integer_bounds(max_pi_bits)?;
        Ok(Part::new(lo, hi, [])
            .and_then(|p| RealSet::new([p]))
            .and_then(|r| r.integer_points()))
    }

    pub(super) fn integer_bounds(
        &self,
        max_pi_bits: Option<u32>,
    ) -> Result<(Bound, Bound), ExactRealOrderError> {
        let lo = if let Some(bound) = self.lo.coordinate() {
            let (floor, ceil) = bound.floor_ceil(max_pi_bits)?;
            let n = if !self.lo.closed() && floor == ceil {
                ceil + 1
            } else {
                ceil
            };
            Bound::Closed(Q::from_integer(n))
        } else {
            Bound::NegInf
        };
        let hi = if let Some(bound) = self.hi.coordinate() {
            let (floor, ceil) = bound.floor_ceil(max_pi_bits)?;
            let n = if !self.hi.closed() && floor == ceil {
                floor - 1
            } else {
                floor
            };
            Bound::Closed(Q::from_integer(n))
        } else {
            Bound::PosInf
        };
        Ok((lo, hi))
    }
}

pub(super) fn compare_coordinates(
    a: &ExactBound,
    b: &ExactBound,
    max_pi_bits: Option<u32>,
) -> Result<Ordering, ExactRealOrderError> {
    use Bound::{Closed, NegInf, Open, PosInf};
    match (a, b) {
        (NegInf, NegInf) | (PosInf, PosInf) => Ok(Equal),
        (NegInf, _) | (_, PosInf) => Ok(Less),
        (PosInf, _) | (_, NegInf) => Ok(Greater),
        (Open(a) | Closed(a), Open(b) | Closed(b)) => a.compare(b, max_pi_bits),
    }
}

#[cfg(test)]
mod tests;
