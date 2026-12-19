//! `Expr.as_coeff_Mul`: a general expression decomposition.

use crate::expr::{Context, Expr};

impl Context {
    /// `e.as_coeff_Mul()` as expressions.
    pub fn as_coeff_mul_expr(&self, e: &Expr) -> (Expr, Expr) {
        let (c, rest) = self.as_coeff_mul(e);
        (self.coeff_times(&c, &self.one()), rest)
    }
}
