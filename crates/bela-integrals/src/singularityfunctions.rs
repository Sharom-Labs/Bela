//! `singularityintegrate(f, x)` (`sympy/integrals/singularityfunctions.py`):
//! the antiderivative of an expression with `SingularityFunction` terms.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::facts;
use crate::error::Result;
use crate::expr::{Expr, Func, Node};
use crate::rewrite::Target;

use super::integral::EvalKw;
use super::{Conds, has_node};

fn is_singularity(e: &Expr) -> bool {
    matches!(e.node(), Node::Func(Func::SingularityFunction, _))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SingularityfunctionsContext {
    /// `singularityintegrate(f, x)`: `None` when `f` has no
    /// `SingularityFunction` or isn't one, a product or a power.
    fn singularityintegrate(&self, f: &Expr, x: &Expr) -> Result<Option<Expr>>;
}

impl SingularityfunctionsContext for crate::Context {
    fn singularityintegrate(&self, f: &Expr, x: &Expr) -> Result<Option<Expr>> {
        if !has_node(f, is_singularity) {
            return Ok(None);
        }
        if let Node::Func(Func::SingularityFunction, args) = f.node() {
            let (y, a, n) = (&args[0], &args[1], &args[2]);
            let n1 = self.add_(vec![n.clone(), self.one()]);
            let s = self.func_(
                Func::SingularityFunction,
                vec![y.clone(), a.clone(), n1.clone()],
            );
            if facts(n).positive() == Some(true) || facts(n).zero() == Some(true) {
                return Ok(Some(self.div_(&s, &n1)));
            } else if [-1, -2, -3, -4].iter().any(|k| *n == self.int(*k)) {
                return Ok(Some(s));
            }
        }
        if matches!(f.node(), Node::Mul(_) | Node::Pow(_)) {
            let expr = self.rewrite(f, Target::DiracDelta)?;
            let expr = self.integrate_kw(&expr, x, &EvalKw::default_kw(Conds::Piecewise))?;
            return self
                .rewrite(&expr, Target::Fn(Func::SingularityFunction))
                .map(Some);
        }
        Ok(None)
    }
}
