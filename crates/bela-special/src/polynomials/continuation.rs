//! Hypergeometric continuations of orthogonal functions in their degree.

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

pub(super) fn jacobi(c: &Context, n: &Expr, a: &Expr, b: &Expr, x: &Expr) -> Option<Expr> {
    let lower = c.add2_(a, &c.one());
    let second = c.add_(vec![n.clone(), lower.clone(), b.clone()]);
    normalized(
        c,
        n,
        &lower,
        hyper(
            c,
            vec![c.neg_(n), second],
            vec![lower.clone()],
            half_distance(c, x),
        ),
    )
}

pub(super) fn gegenbauer(c: &Context, n: &Expr, a: &Expr, x: &Expr) -> Option<Expr> {
    let twice_a = c.mul_(vec![c.int(2), a.clone()]);
    let h = hyper(
        c,
        vec![c.neg_(n), c.add2_(n, &twice_a)],
        vec![c.add2_(a, &c.half())],
        half_distance(c, x),
    );
    normalized(c, n, &twice_a, h)
}

fn half_distance(c: &Context, x: &Expr) -> Expr {
    c.div_(&c.sub_(&c.one(), x), &c.int(2))
}

pub(super) fn legendre(c: &Context, n: &Expr, x: &Expr) -> Expr {
    hyper(
        c,
        vec![c.neg_(n), c.add2_(n, &c.one())],
        vec![c.one()],
        half_distance(c, x),
    )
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

pub(super) fn hermite(c: &Context, prob: bool, n: &Expr, x: &Expr) -> Expr {
    // The two independent confluent hypergeometric solutions are normalized
    // at zero by the value and first derivative of H_n.
    let half = c.half();
    let a = c.div_(&c.neg_(n), &c.int(2));
    let b = c.add2_(&a, &half);
    let power_of_two = if prob { c.neg_(&a) } else { n.clone() };
    let x = if prob {
        c.div_(x, &c.pow_(&c.int(2), &half))
    } else {
        x.clone()
    };
    let z = c.pow_(&x, &c.int(2));
    let gamma = |z| f(c, Func::Gamma, vec![z]);
    let even = c.div_(
        &hyper(c, vec![a.clone()], vec![half], z.clone()),
        &gamma(b.clone()),
    );
    let odd = c.div_(
        &c.mul_(vec![
            c.int(2),
            x,
            hyper(c, vec![b], vec![c.rat(3.into(), 2.into())], z),
        ]),
        &gamma(a),
    );
    c.mul_(vec![
        c.pow_(&c.int(2), &power_of_two),
        c.pow_(&c.pi(), &c.half()),
        c.sub_(&even, &odd),
    ])
}
