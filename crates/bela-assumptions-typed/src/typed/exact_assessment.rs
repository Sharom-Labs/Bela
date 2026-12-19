//! Evidence for an intersection of projected bounds on one real coordinate.

use super::{ExactReal, ExactRealOrderError, ExactRealSet, PiComparisonError};
use bela_ball::Error as BallError;
use bela_core::interrupt;

/// A constraint projected by the caller. A `General` constraint may not be
/// ignored: its truth has not been certified on this coordinate.
#[derive(Clone, Copy, Debug)]
pub enum ExactBoundConstraint<'a> {
    Set(&'a ExactRealSet),
    Tautology,
    Contradiction,
    General,
}

#[derive(Clone, Debug)]
pub enum ExactBoundDeferral {
    /// These original constraint indices still require a proof.
    Constraints(Vec<usize>),
    /// The intersection was proved nonempty but witness selection hit a cap.
    WitnessPrecision,
}

#[derive(Clone, Debug)]
pub enum ExactBoundAssessment {
    Witnessed {
        refinement: Box<ExactRealSet>,
        witness: ExactReal,
    },
    /// The indexed constraints contradict the supplied initial set.
    Refuted { core: Vec<usize> },
    Unverified {
        refinement: Box<ExactRealSet>,
        reason: ExactBoundDeferral,
    },
}

impl ExactRealSet {
    /// Assess a conjunction relative to a certified initial real set.
    /// Precision limits defer a constraint, not a mathematical fact. A
    /// contradiction in the exact constraints can still refute the whole
    /// conjunction. Interrupts and other arithmetic errors propagate.
    pub fn assess_projected_bounds(
        self,
        constraints: &[ExactBoundConstraint<'_>],
        max_pi_bits: Option<u32>,
    ) -> Result<ExactBoundAssessment, ExactRealOrderError> {
        let mut refinement = Box::new(self);
        let mut core = Vec::new();
        let mut pending = Vec::new();
        for (i, constraint) in constraints.iter().enumerate() {
            interrupt::check().map_err(ExactRealOrderError::Algebraic)?;
            match constraint {
                ExactBoundConstraint::Tautology => (),
                ExactBoundConstraint::General => pending.push(i),
                ExactBoundConstraint::Contradiction => {
                    return Ok(ExactBoundAssessment::Refuted { core: vec![i] });
                }
                ExactBoundConstraint::Set(set) => match refinement.meet(set, max_pi_bits) {
                    Ok(Some(next)) => {
                        *refinement = next;
                        core.push(i);
                    }
                    Ok(None) => {
                        core.push(i);
                        return Ok(ExactBoundAssessment::Refuted { core });
                    }
                    Err(e) if is_precision_limit(&e) => pending.push(i),
                    Err(e) => return Err(e),
                },
            }
        }
        if !pending.is_empty() {
            return Ok(ExactBoundAssessment::Unverified {
                refinement,
                reason: ExactBoundDeferral::Constraints(pending),
            });
        }
        match refinement.witness(max_pi_bits) {
            Ok(witness) => Ok(ExactBoundAssessment::Witnessed {
                refinement,
                witness,
            }),
            Err(e) if is_precision_limit(&e) => Ok(ExactBoundAssessment::Unverified {
                refinement,
                reason: ExactBoundDeferral::WitnessPrecision,
            }),
            Err(e) => Err(e),
        }
    }
}

fn is_precision_limit(e: &ExactRealOrderError) -> bool {
    matches!(
        e,
        ExactRealOrderError::Pi(
            PiComparisonError::PrecisionLimit
                | PiComparisonError::Ball(BallError::InvalidPrecision | BallError::ResourceLimit)
        )
    )
}

#[cfg(test)]
mod tests;
