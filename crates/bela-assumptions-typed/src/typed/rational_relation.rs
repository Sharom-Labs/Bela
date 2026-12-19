//! Intake of one-variable rational bounds for an already real coordinate.

use super::{Bound, Part, RealSet};
use num_rational::BigRational;
use bela_core::expr::{Compound, Expr, Node, Special};
use bela_core::{Error, Result, interrupt};

/// Assessment of a conjunction relative to an already-established rational
/// real refinement. `core` and `pending` index the original predicates.
#[derive(Clone, Debug)]
pub enum RationalBoundAssessment {
    Witnessed {
        refinement: RealSet,
        witness: BigRational,
    },
    /// The core, together with the initial set, is unsatisfiable.
    Refuted { core: Vec<usize> },
    /// The refinement is implied by the supported predicates. The others
    /// must still be kept as general conditions; no witness is certified.
    Unverified {
        refinement: RealSet,
        pending: Vec<usize>,
    },
}

impl RealSet {
    /// Assess a conjunction relative to `self`. A witness certifies these
    /// predicates and the initial set only; declaration facts or other
    /// constraints must already be represented in the initial refinement
    /// or supplied in `predicates`.
    pub fn assess_rational_bounds(
        mut self,
        variable: &Expr,
        predicates: &[Expr],
    ) -> Result<RationalBoundAssessment> {
        if !matches!(variable.node(), Node::Symbol(_)) {
            return Err(Error::InvalidArgument(
                "expected a real coordinate symbol".into(),
            ));
        }
        let mut core = Vec::new();
        let mut pending = Vec::new();
        for (i, predicate) in predicates.iter().enumerate() {
            interrupt::check()?;
            match predicate.node() {
                Node::Special(Special::False) => {
                    return Ok(RationalBoundAssessment::Refuted { core: vec![i] });
                }
                Node::Special(Special::True) => continue,
                _ => (),
            }
            let Some(bound) = Self::from_rational_relation(variable, predicate) else {
                pending.push(i);
                continue;
            };
            core.push(i);
            let Some(refined) = self.meet(&bound) else {
                return Ok(RationalBoundAssessment::Refuted { core });
            };
            self = refined;
        }
        if pending.is_empty() {
            return Ok(RationalBoundAssessment::Witnessed {
                witness: self.rational_witness()?,
                refinement: self,
            });
        }
        Ok(RationalBoundAssessment::Unverified {
            refinement: self,
            pending,
        })
    }

    /// Exact real solution set of a comparison between `variable` and one
    /// rational constant. The caller must separately establish the variable's
    /// real domain before using the set as a refinement. `None` means the
    /// predicate is outside this fragment, not that it is false or empty.
    pub fn from_rational_relation(variable: &Expr, predicate: &Expr) -> Option<Self> {
        if !matches!(variable.node(), Node::Symbol(_)) {
            return None;
        }
        let Node::Compound(op, operands) = predicate.node() else {
            return None;
        };
        let [lhs, rhs] = operands.as_ref() else {
            return None;
        };
        let on_left = lhs == variable;
        let bound = if on_left {
            rhs
        } else if rhs == variable {
            lhs
        } else {
            return None;
        };
        let value = bound.as_number()?.to_big_rational()?;
        use Compound::{
            Equality, GreaterThan, LessThan, StrictGreaterThan, StrictLessThan, Unequality,
        };
        let (lo, hi, hole) = match (op, on_left) {
            (Equality, _) => (Bound::Closed(value.clone()), Bound::Closed(value), None),
            (Unequality, _) => (Bound::NegInf, Bound::PosInf, Some(value)),
            (StrictLessThan, true) | (StrictGreaterThan, false) => {
                (Bound::NegInf, Bound::Open(value), None)
            }
            (LessThan, true) | (GreaterThan, false) => (Bound::NegInf, Bound::Closed(value), None),
            (StrictGreaterThan, true) | (StrictLessThan, false) => {
                (Bound::Open(value), Bound::PosInf, None)
            }
            (GreaterThan, true) | (LessThan, false) => (Bound::Closed(value), Bound::PosInf, None),
            _ => return None,
        };
        Self::new([Part::new(lo, hi, hole)?])
    }
}

#[cfg(test)]
mod tests;
