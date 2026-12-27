//! Symbolic continuation for noninteger associated Laguerre orders.

use super::*;
use crate::Context;

/// Use the continuation only when the degree is known not to be an integer.
/// Integer-order construction and its normalization remain polynomial.
pub(super) fn needed(n: &Expr) -> bool {
    facts(n).integer() == Some(false) && facts(n).finite() == Some(true)
}

fn f(c: &Context, head: Func, args: Vec<Expr>) -> Expr {
    c.func_(head, args)
}

fn hyper(c: &Context, a: Vec<Expr>, b: Vec<Expr>, x: Expr) -> Expr {
    f(c, Func::Hyper, vec![c.tuple_(a), c.tuple_(b), x])
}

/// Normalize with Γ(n+b)/(Γ(n+1)Γ(b)). Decline where cancellation
/// through a gamma pole may be required.
fn normalized(c: &Context, n: &Expr, b: &Expr, h: Expr) -> Option<Expr> {
    let gamma = |z| f(c, Func::Gamma, vec![z]);
    let total = c.add2_(n, b);
    if facts(b).positive() != Some(true)
        || facts(&total).positive() != Some(true) && facts(&total).integer() != Some(false)
    {
        return None;
    }
    let den = c.mul_(vec![gamma(c.add2_(n, &c.one())), gamma(b.clone())]);
    Some(c.mul_(vec![c.div_(&gamma(total), &den), h]))
}

pub(super) fn laguerre(c: &Context, n: &Expr, a: &Expr, x: &Expr) -> Option<Expr> {
    let lower = c.add2_(a, &c.one());
    normalized(
        c,
        n,
        &lower,
        hyper(c, vec![c.neg_(n)], vec![lower.clone()], x.clone()),
    )
}
