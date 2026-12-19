//! `kroneckersimp(expr)` from `sympy/simplify/simplify.py`: a product of
//! two Kronecker deltas that can't both be 1 is 0 (Piecewise rewritten as
//! KroneckerDelta first).
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Result;
use crate::expr::{Compound, Expr, Func, Node, Special};
use crate::order::sympy_args;
use crate::traverse::post_order;

fn has_func(e: &Expr, f: Func) -> bool {
    post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| matches!(n.node(), Node::Func(g, _) if *g == f))
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait KroneckersimpContext {
    /// `kroneckersimp(expr)`.
    fn kroneckersimp(&self, expr: &Expr) -> Result<Expr>;
}

impl KroneckersimpContext for crate::Context {
    fn kroneckersimp(&self, expr: &Expr) -> Result<Expr> {
        if !has_func(expr, Func::KroneckerDelta) {
            return Ok(expr.clone());
        }
        let mut newexpr = if has_func(expr, Func::Piecewise) {
            self.rewrite(expr, crate::rewrite::Target::KroneckerDelta)?
        } else {
            expr.clone()
        };
        let mut expr: Option<Expr> = None;
        while expr.as_ref() != Some(&newexpr) {
            expr = Some(newexpr.clone());
            newexpr = self.replace_bottom_up(&newexpr, &mut |m| {
                if !matches!(m.node(), Node::Mul(_)) {
                    return Ok(None);
                }
                let deltas: Vec<Expr> = sympy_args(m)
                    .into_iter()
                    .filter(|a| matches!(a.node(), Node::Func(Func::KroneckerDelta, _)))
                    .collect();
                for i in 0..deltas.len() {
                    for j in i + 1..deltas.len() {
                        if self.kd_args_cancel(deltas[i].args(), deltas[j].args())? {
                            // S.Zero*m, in case of oo etc
                            return Ok(Some(self.mul_(vec![self.zero(), m.clone()])));
                        }
                    }
                }
                Ok(None)
            })?;
        }
        Ok(newexpr)
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait KroneckersimpContextInternal {
    /// `Eq(a, b) is S.true` (`Some(true)`) or `is S.false`.
    fn kd_eq(&self, a: &Expr, b: &Expr) -> Result<Option<bool>>;
    /// `args_cancel(args1, args2)`: one argument equal, the other unequal.
    fn kd_args_cancel(&self, a1: &[Expr], a2: &[Expr]) -> Result<bool>;
}

impl KroneckersimpContextInternal for crate::Context {
    fn kd_eq(&self, a: &Expr, b: &Expr) -> Result<Option<bool>> {
        let e = self.relational(Compound::Equality, a, b)?;
        Ok(match e.node() {
            Node::Special(Special::True) => Some(true),
            Node::Special(Special::False) => Some(false),
            _ => None,
        })
    }
    fn kd_args_cancel(&self, a1: &[Expr], a2: &[Expr]) -> Result<bool> {
        for i1 in 0..2 {
            for i2 in 0..2 {
                if self.kd_eq(&a1[i1], &a2[i2])? == Some(true)
                    && self.kd_eq(&a1[(i1 + 1) % 2], &a2[(i2 + 1) % 2])? == Some(false)
                {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
}
