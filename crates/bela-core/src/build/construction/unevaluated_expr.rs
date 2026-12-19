//! `UnevaluatedExpr` (`sympy.core.expr`): an expression held apart from
//! the expressions around it (`x*UnevaluatedExpr(1/x)` stays a product),
//! released by `doit`. It is a plain `Expr` subclass: it has no
//! assumptions, not even commutativity, so products keep it in place.

use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Node};

impl Context {
    /// `UnevaluatedExpr(arg)`.
    pub fn unevaluated_expr(&self, arg: &Expr) -> Result<Expr> {
        self.check(arg)?;
        Ok(self.intern(Node::Compound(
            Compound::UnevaluatedExpr,
            Box::new([arg.clone()]),
        )))
    }
}
