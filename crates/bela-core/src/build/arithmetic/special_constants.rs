//! Infinite number singletons are kernel scalars, not set operations.

use crate::expr::{Context, Expr, Special};

impl Context {
    pub fn oo(&self) -> Expr {
        self.special(Special::Infinity)
    }

    pub fn neg_oo(&self) -> Expr {
        self.special(Special::NegativeInfinity)
    }
}
