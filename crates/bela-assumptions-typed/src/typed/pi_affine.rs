use num_rational::BigRational;
use std::cmp::Ordering;
use bela_ball::{Ball, Dyadic, Int, Precision};

/// The exact endpoint `a + b*pi` with rational `a` and `b`. A zero
/// coefficient represents an ordinary rational. Equality is structural:
/// distinct rational pairs cannot denote the same real number.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PiAffine {
    rational: BigRational,
    coefficient: BigRational,
}

/// Why no certified comparison was returned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PiComparisonError {
    PrecisionLimit,
    Interrupted,
    Ball(bela_ball::Error),
}

impl PiAffine {
    pub fn new(rational: BigRational, coefficient: BigRational) -> Self {
        Self {
            rational,
            coefficient,
        }
    }

    /// Compare exactly, refining certified enclosures of π as needed.
    /// `max_bits` caps the outer enclosure precision (`None` leaves the
    /// ball engine's own resource limit in force). `interrupted` is polled
    /// before each refinement. Neither exhaustion nor interruption
    /// produces a guessed order or equality.
    pub fn compare(
        &self,
        other: &Self,
        max_bits: Option<u32>,
        interrupted: impl FnMut() -> bool,
    ) -> Result<Ordering, PiComparisonError> {
        let coefficient_order = self.coefficient.cmp(&other.coefficient);
        if coefficient_order == Ordering::Equal {
            return Ok(self.rational.cmp(&other.rational));
        }
        // a+bπ < c+dπ iff π < (c-a)/(b-d) when b>d (reverse when b<d).
        // Comparing π directly avoids enclosure loss in subtraction of
        // nearly equal, possibly huge affine values.
        let threshold =
            (&other.rational - &self.rational) / (&self.coefficient - &other.coefficient);
        refine_pi_bounds(max_bits, interrupted, |lo, hi| {
            // π is irrational, so equality to a rational enclosure boundary
            // proves a strict order too.
            let order = if &threshold <= lo {
                Ordering::Greater
            } else if &threshold >= hi {
                Ordering::Less
            } else {
                return None;
            };
            Some(if coefficient_order.is_lt() {
                order.reverse()
            } else {
                order
            })
        })
    }

    /// Exact floor and ceiling of the endpoint, or a refusal at the precision
    /// limit. If the coefficient of π is nonzero, neither bound can equal
    /// the endpoint; a rational value is handled directly, without a ball.
    pub fn floor_ceil(
        &self,
        max_bits: Option<u32>,
        interrupted: impl FnMut() -> bool,
    ) -> Result<(Int, Int), PiComparisonError> {
        let one = Int::from(1);
        let coefficient_order = self.coefficient.numer().cmp(&Int::from(0));
        if coefficient_order == Ordering::Equal {
            return Ok((
                self.rational.floor().to_integer(),
                self.rational.ceil().to_integer(),
            ));
        }
        refine_pi_bounds(max_bits, interrupted, |pi_lo, pi_hi| {
            let (lo, hi) = if coefficient_order.is_lt() {
                (pi_hi, pi_lo)
            } else {
                (pi_lo, pi_hi)
            };
            let lo_floor = (&self.rational + &self.coefficient * lo)
                .floor()
                .to_integer();
            let hi_floor = (&self.rational + &self.coefficient * hi)
                .ceil()
                .to_integer()
                - &one;
            (lo_floor == hi_floor).then(|| (lo_floor, hi_floor + &one))
        })
    }
}

fn refine_pi_bounds<T>(
    max_bits: Option<u32>,
    interrupted: impl FnMut() -> bool,
    mut decide: impl FnMut(&BigRational, &BigRational) -> Option<T>,
) -> Result<T, PiComparisonError> {
    try_refine_pi_bounds(max_bits, interrupted, |lo, hi| Ok(decide(lo, hi)))
}

pub(super) fn try_refine_pi_bounds<T>(
    max_bits: Option<u32>,
    mut interrupted: impl FnMut() -> bool,
    mut decide: impl FnMut(&BigRational, &BigRational) -> Result<Option<T>, PiComparisonError>,
) -> Result<T, PiComparisonError> {
    let mut bits = max_bits.map_or(64, |cap| cap.min(64));
    if bits == 0 {
        return Err(PiComparisonError::PrecisionLimit);
    }
    loop {
        if interrupted() {
            return Err(PiComparisonError::Interrupted);
        }
        let precision = Precision::new(bits).map_err(PiComparisonError::Ball)?;
        let (lo, hi) = Ball::pi(precision)
            .and_then(|ball| ball.bounds())
            .map_err(PiComparisonError::Ball)?;
        if let Some(value) = decide(&rational_bound(&lo), &rational_bound(&hi))? {
            return Ok(value);
        }
        if max_bits == Some(bits) {
            return Err(PiComparisonError::PrecisionLimit);
        }
        bits = max_bits.map_or(bits.saturating_mul(2), |cap| {
            cap.min(bits.saturating_mul(2))
        });
    }
}

fn rational_bound(bound: &Dyadic) -> BigRational {
    let exponent = bound.exponent();
    if exponent >= 0 {
        BigRational::from_integer(bound.coefficient() << exponent as usize)
    } else {
        BigRational::new(
            bound.coefficient().clone(),
            Int::from(1) << exponent.unsigned_abs() as usize,
        )
    }
}

#[cfg(test)]
mod tests;
