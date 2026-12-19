//! `is_polynomial`, `is_rational_function` and `is_algebraic_expr` from
//! `sympy/core/expr.py` and their `_eval_*` overrides in `add.py`, `mul.py`
//! and `power.py`.

use crate::expr::{Context, Expr, Node, Special};
use crate::number::Number;
use crate::order::sympy_args;
use crate::traverse::post_order;

/// Which predicate.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ExprKind {
    Polynomial,
    RationalFunction,
    AlgebraicExpr,
}

/// `expr in _illegal`: nan, oo, -oo and zoo.
fn illegal(e: &Expr) -> bool {
    matches!(
        e.node(),
        Node::Special(
            Special::NaN | Special::Infinity | Special::NegativeInfinity | Special::ComplexInfinity
        )
    )
}

/// `e.has(*syms)`.
fn has_any(e: &Expr, syms: &[Expr]) -> bool {
    post_order(std::slice::from_ref(e))
        .iter()
        .any(|n| syms.contains(n))
}

impl Context {
    /// `expr.is_polynomial(*syms)` and its siblings; an empty `syms` means
    /// the free symbols.
    pub fn is_expr_kind(&self, e: &Expr, syms: &[Expr], kind: ExprKind) -> Option<bool> {
        let syms: Vec<Expr> = if syms.is_empty() {
            let free: Vec<Expr> = self.free_symbols(e).into_iter().collect();
            if free.is_empty() {
                return Some(kind != ExprKind::RationalFunction || !illegal(e));
            }
            free
        } else {
            syms.to_vec()
        };
        self.eval_expr_kind(e, &syms, kind)
    }

    fn eval_expr_kind(&self, e: &Expr, syms: &[Expr], kind: ExprKind) -> Option<bool> {
        match e.node() {
            // AtomicExpr
            Node::Number(_) | Node::Symbol(_) | Node::Special(_) => {
                Some(kind != ExprKind::RationalFunction || !illegal(e))
            }
            Node::Add(_) | Node::Mul(_) => Some(
                sympy_args(e)
                    .iter()
                    .all(|t| self.eval_expr_kind(t, syms, kind) == Some(true)),
            ),
            Node::Pow([b, x]) => {
                if has_any(x, syms) {
                    return Some(false);
                }
                if !has_any(b, syms) {
                    return Some(true);
                }
                let base = self.eval_expr_kind(b, syms, kind) == Some(true);
                let exp_ok = match (kind, x.as_number()) {
                    (ExprKind::Polynomial, Some(Number::Integer(i))) => !i.is_negative(),
                    (ExprKind::RationalFunction, Some(Number::Integer(_))) => true,
                    (ExprKind::AlgebraicExpr, Some(Number::Integer(_) | Number::Rational(_))) => {
                        true
                    }
                    _ => false,
                };
                Some(base && exp_ok)
            }
            _ => {
                if syms.contains(e) {
                    return Some(true);
                }
                let free = self.free_symbols(e);
                if !syms.iter().any(|s| free.contains(s)) {
                    return Some(true);
                }
                None
            }
        }
    }
}
