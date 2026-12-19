//! Precision-bounded binary accumulation for symbolic numerical evaluation.
//! Exponents and error magnitudes are unbounded; mantissas are shifted only
//! when terms overlap at the requested working precision.

use crate::MpResult;
use crate::int::{Int, bitcount, try_shl};
use num_traits::{Signed, Zero};

#[derive(Clone, Debug)]
pub struct Term {
    pub mantissa: Int,
    pub exponent: Int,
    pub bitcount: Int,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sum {
    pub mantissa: Int,
    pub exponent: Int,
}

/// Accumulate finite, nonzero terms.
/// The caller owns zero filtering, error propagation, special values and rounding.
pub fn accumulate(terms: &[Term], precision: &Int) -> MpResult<Option<Sum>> {
    let mut mantissa = Int::zero();
    let mut exponent = Int::zero();
    let mut any = false;
    let working = precision.clone();
    for term in terms {
        any = true;
        let delta = &term.exponent - &exponent;
        if !delta.is_negative() {
            if delta > working && (mantissa.is_zero() || &delta - bitcount(&mantissa) > working) {
                mantissa = term.mantissa.clone();
                exponent = term.exponent.clone();
            } else {
                mantissa += try_shl(&term.mantissa, delta)?;
            }
        } else {
            let delta = -delta;
            if &delta - &term.bitcount > working {
                if mantissa.is_zero() {
                    mantissa = term.mantissa.clone();
                    exponent = term.exponent.clone();
                }
            } else {
                mantissa = try_shl(&mantissa, delta)? + &term.mantissa;
                exponent = term.exponent.clone();
            }
        }
    }
    Ok(any.then_some(Sum { mantissa, exponent }))
}

#[cfg(test)]
#[path = "evalf_sum/tests.rs"]
mod tests;
