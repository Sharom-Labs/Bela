//! Mellin strip and contour antecedents, SymPy 1.14 / Luke §5.6.
//! Copyright (c) SymPy Development Team, BSD-3-Clause.
use super::*;
use crate::expr::Compound;
#[allow(unused_imports)]
use crate::prelude::*;

mod one;
mod simp;
pub(super) use simp::clear_memo;
mod two;
pub(crate) use simp::condsimp;
pub(crate) use simp::my_unpolarify;

pub(super) fn lt(c: &Context, a: &Expr, b: &Expr) -> Result<Expr> {
    c.canonical_coeff(&c.relational(Compound::StrictLessThan, a, b)?)
}
pub(super) fn and(c: &Context, v: Vec<Expr>) -> Result<Expr> {
    c.and_or(true, v)
}
pub(super) fn re(c: &Context, a: &Expr) -> Expr {
    c.func_(Func::Re, vec![a.clone()])
}
pub(super) fn abs(c: &Context, a: &Expr) -> Expr {
    c.func_(Func::Abs, vec![a.clone()])
}
/// `unbranched_argument(a)`.
fn angle(c: &Context, a: &Expr) -> Expr {
    c.func_(
        Func::PeriodicArgument,
        vec![a.clone(), c.special(Special::Infinity)],
    )
}

/// `_check_antecedents_1(g, x, helper)` for `g` with argument `scale*x`.
pub(super) fn one(c: &Context, g: &G, scale: &Expr, helper: bool) -> Result<Expr> {
    one::antecedents_1(c, g, scale, helper)
}

/// `_check_antecedents(g, h, x)` for arguments `sigma*x` and `omega*x`.
pub(super) fn two(c: &Context, g: &G, h: &G, sigma: &Expr, omega: &Expr) -> Result<Expr> {
    two::antecedents(c, g, h, sigma, omega)
}

/// `_my_unpolarify(cond)`: unpolarify, then `_eval_cond`.
pub(super) fn finish(c: &Context, condition: &Expr) -> Result<Expr> {
    simp::my_unpolarify(c, condition)
}
