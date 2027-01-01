//! The check of a definite integral, whatever method found it.
//!
//! A value is rejected when a [`quadrature`] contradicts it clearly for a choice
//! of the parameters, also if it is right for another one: then it holds under
//! a condition that isn't stated. Where the sign of a parameter isn't known, a
//! negative one is tried besides a positive one. The quadrature has no result for an integral that
//! diverges, oscillates, or converges slowly, and then nothing is said.

#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::facts;
use crate::error::Result;
use crate::expr::{Context, Expr, Node, Special};
use crate::has;
use crate::hash::ExprMap;
use crate::integration::{Singular, singular_points};

use super::{NODES, SAMPLES, illegal, number, quadrature};

/// The relative difference that is no matter of rounding.
const CLEAR: f64 = 1e-4;
/// The work for one check.
const WORK: u64 = 400_000;
/// How many samples of the parameters may leave it open.
const OPEN: usize = 2;

fn rat(c: &Context, p: i64, q: i64) -> Expr {
    c.rat(p.into(), q.into())
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// At a sample of the parameters at least, and wrong at none.
    Right,
    Wrong,
    Open,
}

/// The parameters at sample number `k`, which must agree with their
/// assumptions.
fn sample(c: &Context, parameters: &[Expr], k: usize) -> Option<ExprMap<Expr>> {
    let mut at: ExprMap<Expr> = ExprMap::default();
    for (s, (p, q)) in parameters.iter().zip(SAMPLES[k]) {
        let known = facts(s);
        if known.prime() == Some(true)
            || known.imaginary() == Some(true)
            || known.rational() == Some(false)
            || known.algebraic() == Some(false)
        {
            return None;
        }
        let (mut p, mut q) = (p, q);
        if known.integer() == Some(true) {
            p = p.signum() * (p.abs() / 3 + 1);
            q = 1;
            if known.even() == Some(true) {
                p *= 2;
            } else if known.odd() == Some(true) {
                p = 2 * p + 1;
            }
        }
        if known.positive() == Some(true) || known.nonnegative() == Some(true) {
            p = p.abs();
        } else if known.negative() == Some(true) || known.nonpositive() == Some(true) {
            p = -p.abs();
        }
        at.insert(s.clone(), rat(c, p, q));
    }
    Some(at)
}

/// Whether a sum over other points has the same value from `a` to `b`.
fn twice(c: &Context, f: &Expr, x: &Expr, a: &Expr, b: &Expr) -> bool {
    let Some(first) = quadrature::integral(c, f, x, a, b) else {
        return false;
    };
    let infinite = |e: &Expr, s: Special| *e == c.special(s);
    let within = match (
        infinite(a, Special::NegativeInfinity),
        infinite(b, Special::Infinity),
    ) {
        (true, true) => rat(c, 3, 7),
        (true, false) => c.sub_(b, &rat(c, 7, 5)),
        (false, true) => c.add_(vec![a.clone(), rat(c, 7, 5)]),
        (false, false) => {
            let part = c.mul_(vec![rat(c, 37, 100), c.sub_(b, a)]);
            c.add_(vec![a.clone(), part])
        }
    };
    // A jump at zero is easily missed where it is an end of a piece.
    let mut points = vec![within, c.zero()];
    points.retain(|p| c.is_lt(a, p) == Some(true) && c.is_lt(p, b) == Some(true));
    if let [p, q] = &points[..]
        && c.is_lt(p, q) != Some(true)
    {
        points.swap(0, 1);
    }
    quadrature::split_integral(c, f, x, a, b, &points)
        .is_some_and(|other| (other.0 - first.0).norm() <= 1e-7 * first.1)
}

/// Whether `value` is the integral for the parameters `at`.
fn at_sample(
    c: &Context,
    f: &Expr,
    x: &Expr,
    (a, b): (&Expr, &Expr),
    value: &Expr,
    at: &ExprMap<Expr>,
) -> Verdict {
    let there = |e: &Expr| c.xreplace_one(e, at);
    let (a, b) = (there(a), there(b));
    let (a, b, back) = match c.is_lt(&a, &b) {
        Some(true) => (a, b, false),
        _ if c.is_lt(&b, &a) == Some(true) => (b, a, true),
        _ => return Verdict::Open,
    };
    let value = there(value);
    let value = if matches!(value.node(), Node::Func(crate::expr::Func::Piecewise, _)) {
        c.doit(&value).unwrap_or(value)
    } else {
        value
    };
    let infinite = matches!(
        value.node(),
        Node::Special(
            Special::NaN | Special::Infinity | Special::NegativeInfinity | Special::ComplexInfinity
        )
    );
    if !infinite && illegal(&value) {
        return Verdict::Open;
    }
    let f = there(f);
    let z = if infinite {
        None
    } else {
        let Some(z) = number(c, &value) else {
            return Verdict::Open;
        };
        Some(if back { -z } else { z })
    };
    if let Some(z) = z
        && quadrature::is_close(c, &f, x, (&a, &b), z, CLEAR)
    {
        return Verdict::Right;
    }
    let mut points = vec![];
    let mut sum = quadrature::integral(c, &f, x, &a, &b);
    if sum.is_none() && at.is_empty() {
        // A jump of the integrand, or a root of it, is inside of the range.
        if let Singular::Points(found, _) = singular_points(c, &f, x, [&a, &b])
            && !found.is_empty()
        {
            sum = quadrature::split_integral(c, &f, x, &a, &b, &found);
            points = found;
        }
        let _ = crate::build::take_pending_error();
    }
    let Some((integral, size)) = sum else {
        return Verdict::Open;
    };
    if let Some(z) = z
        && (z - integral).norm() <= CLEAR * size
    {
        return Verdict::Right;
    }
    let mut from = &a;
    for to in points.iter().chain([&b]) {
        if !twice(c, &f, x, from, to) {
            return Verdict::Open;
        }
        from = to;
    }
    if size > 0.0 {
        Verdict::Wrong
    } else {
        Verdict::Open
    }
}

fn parameters_of(c: &Context, list: [&Expr; 4], x: &Expr) -> Vec<Expr> {
    let mut parameters: Vec<Expr> = list
        .into_iter()
        .flat_map(|e| c.free_symbols(e))
        .filter(|s| s != x)
        .collect();
    parameters.sort_by_cached_key(crate::order::sort_key);
    parameters.dedup();
    parameters
}

/// Run a check within its work, without errors of its own.
fn quietly(check: impl FnOnce() -> Verdict) -> Result<Verdict> {
    if bela_mp::mpf::error_maybe_pending() {
        return Ok(Verdict::Open);
    }
    let (found, stopped) =
        crate::interrupt::with_host_error(|| crate::rule_based::within(WORK, check));
    let _ = crate::build::take_pending_error();
    match stopped {
        Some(e) => Err(e),
        None => Ok(found.unwrap_or(Verdict::Open)),
    }
}

/// Whether `f` is written as a polynomial in `x`.
fn is_polynomial(f: &Expr, x: &Expr) -> bool {
    match f.node() {
        _ if f == x || !has(f, x) => true,
        Node::Add(_) | Node::Mul(_) => f.args().iter().all(|e| is_polynomial(e, x)),
        Node::Pow([base, power]) => {
            facts(power).integer() == Some(true)
                && facts(power).nonnegative() == Some(true)
                && is_polynomial(base, x)
        }
        _ => false,
    }
}

/// What the quadrature says about the `value` of `Integral(f, (x, a, b))`.
pub(crate) fn verdict(
    c: &Context,
    f: &Expr,
    x: &Expr,
    (a, b): (&Expr, &Expr),
    value: &Expr,
) -> Result<Verdict> {
    let parameters = parameters_of(c, [f, a, b, value], x);
    if a == b
        || has(value, x)
        || parameters.len() > SAMPLES[0].len()
        || !crate::rule_based::understood(f, NODES)
        || is_polynomial(f, x)
    {
        return Ok(Verdict::Open);
    }
    quietly(|| {
        let samples = if parameters.is_empty() { 1 } else { 5 };
        // The samples start with positive values, and then negative ones.
        let signed = parameters.iter().all(|s| {
            facts(s).extended_nonnegative() == Some(true)
                || facts(s).extended_nonpositive() == Some(true)
        });
        let needed = if signed { 1 } else { 2 };
        let (mut right, mut open) = (false, 0);
        for k in 0..samples {
            let found = sample(c, &parameters, k)
                .map(|at| at_sample(c, f, x, (a, b), value, &at))
                .unwrap_or(Verdict::Open);
            match found {
                Verdict::Wrong => return Verdict::Wrong,
                Verdict::Right => right = true,
                Verdict::Open => {
                    open += 1;
                    if open == OPEN {
                        break;
                    }
                }
            }
            if right && k + 1 >= needed {
                break;
            }
        }
        if right { Verdict::Right } else { Verdict::Open }
    })
}

/// Whether the quadrature agrees at every sample that decides anything, and at
/// two at least if there are parameters: also at one off the real line for
/// those that may be there.
pub(crate) fn always_right(
    c: &Context,
    f: &Expr,
    x: &Expr,
    (a, b): (&Expr, &Expr),
    value: &Expr,
) -> Result<bool> {
    let parameters = parameters_of(c, [f, a, b, value], x);
    if has(value, x) || parameters.len() > SAMPLES[0].len() {
        return Ok(false);
    }
    let i = c.imaginary_unit();
    let mut right = 0;
    for k in 0..if parameters.is_empty() {
        1
    } else {
        SAMPLES.len() + 1
    } {
        let Some(mut at) = sample(c, &parameters, k % SAMPLES.len()) else {
            return Ok(false);
        };
        if k == SAMPLES.len() {
            for (s, v) in &mut at {
                if facts(s).real().is_none() {
                    let imaginary = c.mul_(vec![rat(c, 3, 5), i.clone()]);
                    *v = c.add_(vec![v.clone(), imaginary]);
                }
            }
        }
        match quietly(|| at_sample(c, f, x, (a, b), value, &at))? {
            Verdict::Right => right += 1,
            Verdict::Wrong => return Ok(false),
            Verdict::Open => {}
        }
    }
    Ok(right >= if parameters.is_empty() { 1 } else { 2 })
}
