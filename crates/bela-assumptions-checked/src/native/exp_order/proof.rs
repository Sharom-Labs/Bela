//! Pure replay of the versioned ExpOrder theorem; no expression or solver imports.
use super::super::{Linear, Q, bounded, check_linear, polarity, validate_linear};

/// Exact affine form over an ordered list of finite-real binders.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::native) struct Form(pub(in crate::native) Vec<Q>, pub(in crate::native) Q);

/// V1 theorem: under the recorded inequalities, exp(left) <[=] exp(right)
/// (or its complement). Indices in the sum refer to premise hypotheses.
#[derive(Clone, Debug)]
pub(in crate::native) struct Proof {
    pub(super) left: Form,
    pub(super) right: Form,
    pub(super) strict: bool,
    pub(super) negative: bool,
    pub(super) premises: Vec<Linear>,
    pub(super) model: Vec<Q>,
    pub(super) sum: Vec<(usize, Q)>,
}

impl Proof {
    /// Replay has no dependency on the admission AST or on graph search.
    pub(in crate::native) fn replay(&self) -> Option<bool> {
        for Form(cs, c) in [&self.left, &self.right] {
            if cs.len() != self.model.len() || !cs.iter().chain([c]).all(bounded) {
                return None;
            }
        }
        let query = self.left.compare(&self.right, self.strict);
        validate_linear(&self.premises, &query, &self.model)?;
        let goal = polarity(&query, self.negative);
        // exp_lt_exp / exp_le_exp over ℝ (including reversed complements).
        check_linear(&self.premises, &goal, &self.sum).then_some(!self.negative)
    }
}

impl Form {
    pub(in crate::native) fn compare(&self, rhs: &Self, strict: bool) -> Linear {
        Linear {
            coefficients: self.0.iter().zip(&rhs.0).map(|(a, b)| a - b).collect(),
            constant: &self.1 - &rhs.1,
            strict,
        }
    }
}
