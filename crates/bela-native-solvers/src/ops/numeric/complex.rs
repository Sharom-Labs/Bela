//! Certified complex evaluation uses the same ball arithmetic as real
//! evaluation. Algebraic roots supply exact isolating boxes, not estimates.
use std::collections::HashSet;

use num_rational::BigRational;
use bela_ball::{Ball, ComplexBall, Precision};
use bela_ball_eval::{Failure, MAX_NODES, MAX_PRECISION, certified_decimal, evaluate_complex_at};
use bela_core::{Compound, Expr, Node};
use bela_polytools::rootof::{Interval, evalf::RootofEvalfContext};

use super::NumericValue;
use crate::{Result, Value};

fn box_interval(lo: BigRational, hi: BigRational, p: Precision) -> Result<Ball> {
    let enclose = |q: BigRational| Ball::rational(q.numer().clone(), q.denom().clone(), p)?.bounds();
    let lo = enclose(lo).map_err(super::value::ball_error)?.0;
    let hi = enclose(hi).map_err(super::value::ball_error)?.1;
    Ball::from_bounds(lo, hi).map_err(super::value::ball_error)
}

fn root_box(root: &Expr, p: Precision) -> Result<ComplexBall> {
    let c = root.context();
    // This refines the cached isolating interval; the numerical result it
    // returns is deliberately ignored. Use the exact endpoints below. A
    // caller can ask for more digits than the isolation budget can furnish.
    const ROOT_REFINEMENT_BITS: u32 = 1024;
    c.crootof_evalf(root, i64::from(p.bits().min(ROOT_REFINEMENT_BITS)))?;
    match c.crootof_interval(root)? {
        Interval::Real(r) => ComplexBall::real(box_interval(r.a(), r.b(), p)?)
            .map_err(super::value::ball_error),
        Interval::Complex(r) => Ok(ComplexBall {
            re: box_interval(r.ax(), r.bx(), p)?,
            im: box_interval(r.ay(), r.by(), p)?,
        }),
    }
}

pub(super) fn at(e: &Expr, bits: u32) -> Result<ComplexBall> {
    let p = Precision::new(bits).map_err(super::value::ball_error)?;
    let mut todo = vec![e];
    let mut seen = HashSet::new();
    let mut roots = Vec::new();
    while let Some(term) = todo.pop() {
        if !seen.insert(term) {
            continue;
        }
        if seen.len() > MAX_NODES || todo.len() + term.args().len() > 4 * MAX_NODES {
            return Err(super::failure(0, Failure::NodeBudget, None));
        }
        if matches!(term.node(), Node::Compound(Compound::CRootOf, _)) {
            roots.push((term.clone(), root_box(term, p)?));
        } else {
            todo.extend(term.args());
        }
    }
    evaluate_complex_at(e, &roots, bits).map_err(|error| super::failure(0, error, None))
}

pub(super) fn evaluate(e: &Expr, digits: u32, evidence: Option<Value>) -> Result<Value> {
    // Root refinement is more expensive than scalar ball operations. Try a
    // small sequence of working precisions; if a component overlaps zero,
    // keep its certified enclosure rather than printing digits for it.
    let bits = (digits.saturating_mul(3322) / 1000 + 48).min(MAX_PRECISION);
    let limit = bits.saturating_mul(4).min(MAX_PRECISION);
    let mut bits = bits;
    let complete = |ball: &Ball| {
        (ball.is_exact() && ball.midpoint().is_zero())
            || certified_decimal(ball, digits).is_some_and(|d| d.digits == digits)
    };
    loop {
        let ball = at(e, bits)?;
        if (complete(&ball.re) && complete(&ball.im)) || bits == limit {
            return Ok(NumericValue::certified_complex(ball, digits, evidence)?.value());
        }
        bits = bits.saturating_mul(2).min(limit);
    }
}
