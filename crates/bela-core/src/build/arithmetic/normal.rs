//! `Expr.normal()` (`sympy/core/expr.py`): `n/d` of `as_numer_denom`,
//! used by `radsimp`, the gruntz algorithm and simplification.

use crate::expr::{Context, Expr};

impl Context {
    /// `expr.normal()`.
    pub fn normal_pub(&self, e: &Expr) -> Expr {
        self.normal(e)
    }

    /// `expr.normal()`.
    pub fn normal(&self, e: &Expr) -> Expr {
        let (n, d) = self.as_numer_denom(e);
        if d.is_one() {
            return n;
        }
        if d.as_number().is_some() {
            return self.unevaluated_mul(vec![n, self.div_(&self.one(), &d)]);
        }
        if crate::calculus::accumbounds::is_accum(&n) || crate::calculus::accumbounds::is_accum(&d)
        {
            return self.py_div(&n, &d).unwrap_or_else(|error| {
                crate::build::defer_error(error);
                e.clone()
            });
        }
        self.div_(&n, &d)
    }
}
