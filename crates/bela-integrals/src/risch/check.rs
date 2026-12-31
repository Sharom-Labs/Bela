//! A quick check of an answer: enclosures of its derivative and of the
//! integrand at a few points. Where they are apart the answer is wrong for
//! certain, which a relation between constants that the tower doesn't know can
//! cause. A point where a value is out of range says nothing. Everything else
//! is left to the thorough check of the finished answer
//! (`crate::rule_based::disproved`), which takes longer.
use bela_ball_eval::{Ball, ComplexBall, Dyadic, proves_complex_unequal};

use super::basics::diff;
use crate::assume::facts;
use crate::expr::{Context, Expr, Node};
#[allow(unused_imports)]
use crate::prelude::*;
use crate::traverse::post_order;

/// Real and imaginary part of `x`, in units of 1/16.
const POINTS: [(i64, i64); 4] = [(21, 0), (-13, 0), (9, 5), (-6, 7)];

/// Whether `r + i`, `i` an integral or 0, is certainly no antiderivative of
/// `f`.
pub(crate) fn is_wrong(c: &Context, f: &Expr, x: &Expr, r: &Expr, i: &Expr) -> bool {
    let rest = match i.args() {
        [g, ..] if crate::is_integral(i) => c.sub_(f, g),
        _ => f.clone(),
    };
    // A float stands for a range of numbers.
    let inexact = |e: &Expr| matches!(e.node(), Node::Number(n) if !n.is_exact());
    if post_order(&[rest.clone(), r.clone()]).iter().any(inexact) {
        return false;
    }
    let ball = |n: i64| Dyadic::new(n.into(), -4).ok().map(Ball::exact);
    let mut at = vec![];
    for (k, s) in c.free_symbols(&c.add2_(&rest, r)).iter().enumerate() {
        if s == x {
            continue;
        }
        // The value has to be one that the assumptions allow.
        let known = facts(s);
        if known.integer().is_some() || known.positive() == Some(false) {
            return false;
        }
        let (Some(re), Some(im)) = (ball(17 + 10 * k as i64), ball(0)) else {
            return false;
        };
        at.push((s.clone(), ComplexBall { re, im }));
    }
    let Ok(derivative) = diff(c, r, x) else {
        let _ = crate::build::take_pending_error();
        return false;
    };
    let known = facts(x);
    POINTS.into_iter().any(|(re, im)| {
        let allowed = (re > 0 || known.positive().is_none() && known.negative().is_none())
            && (im == 0 || known.real().is_none());
        let (true, Some(re), Some(im)) = (allowed, ball(re), ball(im)) else {
            return false;
        };
        let mut at = at.clone();
        at.push((x.clone(), ComplexBall { re, im }));
        proves_complex_unequal(&derivative, &at, &rest, &at)
    })
}
