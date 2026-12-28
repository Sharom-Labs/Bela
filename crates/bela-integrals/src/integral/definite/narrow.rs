//! Where an integrand may have a feature too narrow for a sum over the whole
//! range: the center of a Gaussian or of a line, a step, a peak beside a pole.
//!
//! The integrand itself doesn't show them between its nodes, but what makes
//! them does: the argument of an exponential and the base of a power are smooth,
//! and the feature is at a zero or an extremum of theirs.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::expr::{Context, Expr, Func, Node, Special};
use crate::rule_based::verify::simplest;
use crate::traverse::{has, post_order};

/// The parts of the range in which one zero of each expression is found.
const PARTS: usize = 97;
/// From this power on, a smooth base makes a narrow peak.
const HIGH: f64 = 8.0;
/// The largest number of points that are of use.
const MOST: usize = 24;

/// The part of the way to an end in which the sum sees what changes.
const SEEN: f64 = 0.1;

/// The expressions whose zeros and extrema are where `f` may be narrow, and
/// whether each is the base of a power.
fn smooth_parts(f: &Expr, x: &Expr) -> Vec<(Expr, bool)> {
    let mut found: Vec<(Expr, bool)> = vec![];
    for n in post_order(std::slice::from_ref(f)) {
        let (part, base) = match n.node() {
            Node::Func(
                Func::Exp
                | Func::Sinh
                | Func::Cosh
                | Func::Tanh
                | Func::Coth
                | Func::Sech
                | Func::Csch
                | Func::Erf
                | Func::Erfc,
                a,
            ) => (&a[0], false),
            Node::Pow([_, power]) if has(power, x) => (power, false),
            Node::Pow([base, power])
                if power
                    .as_number()
                    .map(crate::number::Number::to_f64)
                    .is_some_and(|p| !(0.0..HIGH).contains(&p)) =>
            {
                (base, true)
            }
            _ => continue,
        };
        let part = (part.clone(), base);
        if part.0 != *x && has(&part.0, x) && !found.contains(&part) {
            found.push(part);
        }
    }
    found
}

/// The points in `a < x < b`, in order, next to which `f` is narrow for a sum
/// from `a` to `b`; `None` if there are too many. `f` has no symbol but `x`.
pub(super) fn points(c: &Context, f: &Expr, x: &Expr, a: &Expr, b: &Expr) -> Option<Vec<Expr>> {
    let parts = smooth_parts(f, x);
    if parts.is_empty() {
        return Some(vec![]);
    }
    let end = |e: &Expr| match e.node() {
        Node::Special(Special::Infinity) => Some(f64::INFINITY),
        Node::Special(Special::NegativeInfinity) => Some(f64::NEG_INFINITY),
        _ => super::number(c, e).map(|z| z.re),
    };
    let (low, high) = (end(a)?, end(b)?);
    // No node is at a round number, where a zero has no sign.
    let node = |k: usize| {
        let t = (k as f64 + 0.4871) / PARTS as f64;
        match (low.is_finite(), high.is_finite()) {
            (true, true) => low + (high - low) * t,
            (true, false) => low + t / (1.0 - t),
            (false, true) => high - t / (1.0 - t),
            (false, false) => (2.0 * t - 1.0) / (t * (1.0 - t)),
        }
    };
    // Where the nodes crowd, or are next to those of another part.
    let dense = match (low.is_finite(), high.is_finite()) {
        (true, true) => [low, high],
        (true, false) => [low, low],
        (false, true) => [high, high],
        (false, false) => [0.0, 0.0],
    };
    let mut found: Vec<f64> = vec![];
    for (part, base) in parts {
        let slope = crate::diff::diff(&part, x);
        if crate::build::take_pending_error().is_some() {
            return None;
        }
        let value = |g: &Expr, v: f64| {
            let v = c.number(crate::number::Number::float(v)?);
            let mut none = |_: &Expr| None;
            crate::meijer::probe_float::value_within(g, &[(x.clone(), v)], &mut none, f64::INFINITY)
                .map(|z| z.re)
                .filter(|v| !v.is_nan())
        };
        // Whether the integrand is another one at a distance that the sum sees.
        let is_narrow = |p: f64| {
            let distance = dense.iter().map(|d| (p - d).abs()).fold(f64::MAX, f64::min);
            let Some(here) = value(&part, p) else {
                return true;
            };
            [-1.0, 1.0].iter().any(|side| {
                value(&part, p + side * SEEN * distance).is_none_or(|there| {
                    if base {
                        there.abs() > 2.0 * here.abs() || here.abs() > 2.0 * there.abs()
                    } else {
                        (there - here).abs() > 1.0
                    }
                })
            })
        };
        for g in [&part, &slope.ok()?] {
            if !has(g, x) {
                continue;
            }
            let at = |v: f64| value(g, v);
            let values: Vec<_> = (0..PARTS).map(|k| (node(k), at(node(k)))).collect();
            for pair in values.windows(2) {
                let [(mut from, Some(u)), (mut to, Some(v))] = *pair else {
                    continue;
                };
                if (u < 0.0) == (v < 0.0) {
                    continue;
                }
                for _ in 0..80 {
                    let middle = from + (to - from) / 2.0;
                    match at(middle) {
                        Some(w) if (w < 0.0) == (u < 0.0) => from = middle,
                        Some(_) => to = middle,
                        None => break,
                    }
                }
                if is_narrow(to) {
                    found.push(to);
                }
            }
        }
    }
    found.sort_by(f64::total_cmp);
    // Halves in the same way differ in the last digits only.
    found.dedup_by(|p, q| (*p - *q).abs() <= 1e-13 * p.abs().max(1e-3));
    found.retain(|p| {
        let next = |k: &f64| k.is_finite() && (p - k).abs() <= 1e-12 * k.abs().max(1.0);
        ![low, high].iter().any(next)
    });
    if found.len() > MOST {
        return None;
    }
    let point = |v: &f64| {
        let near = 4e-16 * v.abs().max(1e-3);
        // Past this the numerator may not fit.
        let (n, d) = if v.abs() < 1e6 {
            simplest(v - near, v + near)
        } else {
            (v.round() as i64, 1)
        };
        c.rat(n.into(), d.into())
    };
    let mut points: Vec<Expr> = found.iter().map(point).collect();
    points.dedup();
    points.retain(|p| c.is_lt(a, p) == Some(true) && c.is_lt(p, b) == Some(true));
    Some(points)
}
