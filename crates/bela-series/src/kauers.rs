//! `finite_diff` and `finite_diff_kauers` (`sympy/series/kauers.py`).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Node};

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait KauersContext {
    /// `finite_diff(expression, variable, increment)`: the difference
    /// `expression(variable + increment) - expression(variable)`, both
    /// expanded.
    fn finite_diff(&self, e: &Expr, variable: &Expr, increment: &Expr) -> Result<Expr>;
    /// `finite_diff_kauers(sum)`: the difference operator of a `Sum`,
    /// its summand at `upper + 1` for each limit.
    fn finite_diff_kauers(&self, sum: &Expr) -> Result<Expr>;
}

impl KauersContext for crate::Context {
    fn finite_diff(&self, e: &Expr, variable: &Expr, increment: &Expr) -> Result<Expr> {
        let e = self.expand(e)?;
        let shifted = self.subs(
            &e,
            variable,
            &self.add_(vec![variable.clone(), increment.clone()]),
        )?;
        let shifted = self.expand(&shifted)?;
        Ok(self.sub_(&shifted, &e))
    }
    fn finite_diff_kauers(&self, sum: &Expr) -> Result<Expr> {
        let Node::Compound(Compound::Sum, args) = sum.node() else {
            return Err(Error::Attribute(format!(
                "'{}' object has no attribute 'function'",
                crate::order::class_name(sum)
            )));
        };
        let mut function = args[0].clone();
        for l in &args[1..] {
            let l = l.args();
            let last = &l[l.len() - 1];
            function = self.subs(&function, &l[0], &self.add_(vec![last.clone(), self.one()]))?;
        }
        Ok(function)
    }
}
