//! General scalar pivot predicates and numeric absolute value.
use crate::build::num::Coeff;
use crate::{Context, Expr};

impl Context {
    /// `x.is_zero` (`_iszero`).
    pub fn is_zero_fact(&self, e: &Expr) -> Option<bool> {
        crate::assume::facts(e).zero()
    }

    /// `_is_zero_after_expand_mul(x)`: `expand_mul(x) == 0`.
    pub fn is_zero_after_expand_mul(&self, e: &Expr) -> bool {
        self.expand_mul_deep(e).is_zero()
    }

    /// `abs(x)` of a number, for partial pivoting.
    pub fn number_abs(&self, e: &Expr) -> Expr {
        match Coeff::of(e) {
            Some(c) if c.is_negative() => self.neg_(e),
            _ => e.clone(),
        }
    }
}
