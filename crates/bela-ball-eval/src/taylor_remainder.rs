//! Real Taylor remainders with interval coefficients. Unlike a formal
//! order term, the result encloses the residual on the entire input box.
use std::collections::HashMap;

use bela_ball::{Ball, Dyadic, Precision};
use bela_core::Expr;

use crate::{Failure, MAX_PRECISION, Result, taylor::series_bound};

/// Bound `residual` at every `x` in `region`, holding the other bindings
/// fixed pointwise. The real Taylor theorem applies along the segment from
/// zero to each point. Analyticity on that segment is checked by the ball
/// Taylor evaluator (for example a reciprocal denominator may not hit zero).
/// Lower coefficients are included, not assumed to vanish: this is valid
/// even if the candidate symbolic polynomial was not the Taylor polynomial.
pub fn taylor_remainder(
    residual: &Expr,
    x: &Expr,
    region: &Ball,
    fixed: &HashMap<Expr, Ball>,
    degree: usize,
    bits: u32,
) -> Result<Ball> {
    if degree > 64 || !(16..=MAX_PRECISION).contains(&bits) {
        return Err(Failure::InvalidOptions);
    }
    let p = Precision::new(bits)?;
    let zero = Dyadic::integer(0)?;
    let (mut lo, mut hi) = region.bounds()?;
    if lo.compare(&zero)?.is_gt() {
        lo = zero.clone();
    }
    if hi.compare(&zero)?.is_lt() {
        hi = zero.clone();
    }
    let span = Ball::from_bounds(lo, hi)?;
    let derivative = series_bound(residual, x, &span, degree + 1, p, fixed)?
        .pop()
        .expect("nonempty Taylor jet");
    let at_zero = series_bound(residual, x, &Ball::exact(zero), degree, p, fixed)?;
    // Horner evaluation, including the enclosed Lagrange coefficient in
    // the highest slot. The direct dependency between repeated `x` factors
    // can widen this interval but cannot narrow it unsoundly.
    at_zero.iter().rev().try_fold(derivative, |tail, term| {
        Ok(tail.mul(region, p)?.add(term, p)?)
    })
}

#[cfg(test)]
mod tests;
