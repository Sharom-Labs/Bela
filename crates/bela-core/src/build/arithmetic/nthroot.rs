//! Kernel entry point; the polynomial-heavy algorithm lives with polytools.
use crate::{Context, Expr, Result};

impl Context {
    pub fn nthroot(&self, expr: &Expr, n: &Expr, max_len: usize, prec: i64) -> Result<Expr> {
        crate::ext::polys::polys().nthroot(self, expr, n, max_len, prec)
    }
}
