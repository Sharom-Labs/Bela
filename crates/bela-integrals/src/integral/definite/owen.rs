//! Antiderivatives with Owen's T function, without their jumps on the real line.
//!
//! For real integrands, the second argument `a` of `owens_t(h, a)` is often `I*u`
//! with a real `u`, which passes 1 or -1 inside of the range. As `atan(a)/(2*pi)`
//! less an entire function, it then has a logarithm that is infinite there, and its
//! real part steps from 0 to 1/4 or -1/4. Other terms cancel the logarithm, but not
//! the step. `Ei(v)` steps as `log(v)` does where an imaginary `v` passes zero. All
//! steps are taken out at both ends of a range. Where `a` is infinite, the range
//! is split.

#[allow(unused_imports)]
use crate::prelude::*;

use super::settled;
use crate::assume::facts;
use crate::error::Result;
use crate::expr::{Context, Expr, Func, Node};
use crate::has;
use crate::hash::ExprMap;
use crate::traverse::post_order;

/// The most points where the second arguments are infinite.
const POLES: usize = 4;

/// The difference between the ends of the range, without the steps of `owens_t` and
/// `Ei` and without the terms whose derivative is zero, which have jumps only.
/// `None` without an `owens_t`, or if the steps aren't known.
pub(super) fn difference(
    c: &Context,
    primitive: &Expr,
    x: &Expr,
    [a, b]: [&Expr; 2],
) -> Result<Option<Expr>> {
    let owen = |n: &Expr| matches!(n.node(), Node::Func(Func::OwensT, _)) && has(n, x);
    if !post_order(std::slice::from_ref(primitive)).iter().any(owen) {
        return Ok(None);
    }
    let Some(rest) = settled(without_constant_terms(c, primitive, x).map(Some))? else {
        return Ok(None);
    };
    let Some(poles) = poles(c, &rest, x, [a, b]) else {
        return Ok(None);
    };
    let mut parts = vec![];
    let mut from = a;
    for to in poles.iter().chain([b]) {
        let Some(from_end) = without_steps(c, &rest, x, from, "+")? else {
            return Ok(None);
        };
        let Some(to_end) = without_steps(c, &rest, x, to, "-")? else {
            return Ok(None);
        };
        let Some(part) = super::difference(c, [&from_end, &to_end], x, [from, to])? else {
            return Ok(None);
        };
        parts.push(part);
        from = to;
    }
    Ok(Some(c.add_(parts)))
}

/// Where between `a` and `b` a linear denominator in the second argument of an
/// `owens_t` is zero, in order. `None` if there are too many.
fn poles(c: &Context, e: &Expr, x: &Expr, [a, b]: [&Expr; 2]) -> Option<Vec<Expr>> {
    let mut poles: Vec<Expr> = vec![];
    for n in post_order(std::slice::from_ref(e)) {
        let Node::Func(Func::OwensT, args) = n.node() else {
            continue;
        };
        for n in post_order(&args[1..]) {
            let Node::Pow([base, exponent]) = n.node() else {
                continue;
            };
            if !has(base, x) || c.is_lt(exponent, &c.zero()) != Some(true) {
                continue;
            }
            let Some(coefficients) = c.linear_coeffs(base, std::slice::from_ref(x)) else {
                continue;
            };
            let [slope, rest] = &coefficients[..] else {
                continue;
            };
            let pole = c.neg_(&c.div_(rest, slope));
            let inside = c.is_lt(a, &pole) == Some(true) && c.is_lt(&pole, b) == Some(true);
            if inside && !poles.contains(&pole) {
                let at = poles
                    .iter()
                    .position(|p| c.is_lt(&pole, p) == Some(true))
                    .unwrap_or(poles.len());
                poles.insert(at, pole);
            }
        }
    }
    (poles.len() <= POLES).then_some(poles)
}

/// `e` less the steps that its functions have taken at the end `at`.
fn without_steps(c: &Context, e: &Expr, x: &Expr, at: &Expr, side: &str) -> Result<Option<Expr>> {
    let mut map: ExprMap<Expr> = ExprMap::default();
    for n in post_order(std::slice::from_ref(e)) {
        let (argument, one) = match n.node() {
            Node::Func(Func::OwensT, args) => (&args[1], true),
            Node::Func(Func::Ei, args) => (&args[0], false),
            _ => continue,
        };
        if !has(argument, x) {
            continue;
        }
        let Some(u) = settled(imaginary_part(c, argument, x, at, side))? else {
            return Ok(None);
        };
        let past = if one { c.one() } else { c.zero() };
        let sign = match (c.is_lt(&past, &u), c.is_lt(&u, &c.neg_(&past))) {
            (Some(true), _) => 1,
            (_, Some(true)) => -1,
            (Some(false), Some(false)) => continue,
            _ => return Ok(None),
        };
        let step = if one {
            c.rat(sign.into(), 4.into())
        } else {
            c.mul_(vec![
                c.rat(sign.into(), 2.into()),
                c.pi(),
                c.imaginary_unit(),
            ])
        };
        map.insert(n.clone(), c.sub_(&n, &step));
    }
    Ok(Some(c.xreplace_one(e, &map)))
}

/// `u` where the limit of `e` is `I*u`, and zero where it isn't imaginary.
fn imaginary_part(c: &Context, e: &Expr, x: &Expr, at: &Expr, side: &str) -> Result<Option<Expr>> {
    let turned = c.neg_(&c.mul_(vec![c.imaginary_unit(), e.clone()]));
    let u = c.limit(&c.expand_(&turned), x, at, side)?;
    Ok(Some(if facts(&u).extended_real() == Some(true) {
        u
    } else {
        c.zero()
    }))
}

/// `e` without the terms with inverse tangents and logarithms, where the derivative
/// of their sum is zero, such as `atan(x) + atan(1/x)`.
fn without_constant_terms(c: &Context, e: &Expr, x: &Expr) -> Result<Expr> {
    let expanded = c.expand_mul_(e);
    let Node::Add(terms) = expanded.node() else {
        return Ok(expanded);
    };
    let steps = |term: &&Expr| {
        has(term, x)
            && post_order(std::slice::from_ref(*term)).iter().all(|n| {
                !has(n, x)
                    || match n.node() {
                        Node::Func(f, _) => {
                            matches!(
                                f,
                                Func::Atan | Func::Acot | Func::Atanh | Func::Acoth | Func::Log
                            )
                        }
                        _ => true,
                    }
            })
    };
    let (steps, kept): (Vec<&Expr>, Vec<&Expr>) = terms.iter().partition(steps);
    if steps.is_empty() {
        return Ok(expanded);
    }
    let sum = c.add_(steps.into_iter().cloned().collect());
    let slope = c.simplify(&c.diff1(&sum, x)?, Default::default())?;
    Ok(if slope.is_zero() {
        c.add_(kept.into_iter().cloned().collect())
    } else {
        expanded
    })
}
