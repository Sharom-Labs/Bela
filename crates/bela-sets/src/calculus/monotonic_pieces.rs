//! Monotonicity of a real function that is smooth between finitely many
//! points only: the derivative decides on each piece, and the one-sided limits
//! and the value at each point between them.
#[allow(unused_imports)]
use crate::prelude::*;

use super::singularities::{Monotonic, signs_between};
use crate::assume::{Fact, facts};
use crate::error::{Error, Result};
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::set_node::set_kind;
use crate::traverse::post_order;

/// Where a function or its derivative may jump.
pub(super) enum Breaks {
    /// At these points of the interval only, in ascending order.
    Points(Vec<Expr>),
    /// Not known.
    Unknown,
}

/// The [`Breaks`] of `e` in `interval`; `x` is a real symbol. Poles are left to
/// `singularities`.
pub(super) fn breaks(c: &Context, e: &Expr, x: &Expr, interval: &Expr) -> Result<Breaks> {
    let one = c.one();
    // Whether `u` is real inside the interval: as a function of a real number,
    // or of one on the right side of an end.
    let (low, high) = (c.set_inf(interval)?, c.set_sup(interval)?);
    let distance = c.dummy(Some("t"), &[(Fact::Positive, true)], None)?;
    let mut inside = vec![];
    if facts(&low).finite() == Some(true) {
        inside.push(c.add2_(&low, &distance));
    }
    if facts(&high).finite() == Some(true) {
        inside.push(c.sub_(&high, &distance));
    }
    let real_inside = |u: &Expr| -> Result<bool> {
        if facts(u).real() == Some(true) {
            return Ok(true);
        }
        for at in &inside {
            if facts(&c.subs_(u, x, at)?).real() == Some(true) {
                return Ok(true);
            }
        }
        Ok(false)
    };
    // The breaks are zeros of these.
    let mut zeros_of: Vec<Expr> = vec![];
    for n in post_order(std::slice::from_ref(e)) {
        if !c.has_free_expr(&n, x) {
            continue;
        }
        match n.node() {
            Node::Pow([b, exponent]) => {
                let smooth = matches!(b.node(), Node::Special(Special::E))
                    || !c.has_free_expr(b, x)
                    || facts(exponent).integer() == Some(true) && !c.has_free_expr(exponent, x);
                if !smooth {
                    zeros_of.push(b.clone());
                }
            }
            Node::Func(f, a) => {
                let u = &a[0];
                match f {
                    Func::Abs
                    | Func::Sign
                    | Func::Arg
                    | Func::Heaviside
                    | Func::DiracDelta
                    | Func::Log
                    | Func::Acot
                    | Func::Acsch => {
                        if !real_inside(u)? {
                            return Ok(Breaks::Unknown);
                        }
                        zeros_of.push(u.clone());
                    }
                    Func::Asin
                    | Func::Acos
                    | Func::Acosh
                    | Func::Atanh
                    | Func::Asec
                    | Func::Acsc
                    | Func::Asech
                    | Func::Acoth => {
                        if !real_inside(u)? {
                            return Ok(Breaks::Unknown);
                        }
                        zeros_of.push(c.sub_(u, &one));
                        zeros_of.push(c.add2_(u, &one));
                        if matches!(f, Func::Asec | Func::Acsc | Func::Asech | Func::Acoth) {
                            zeros_of.push(u.clone());
                        }
                    }
                    Func::Min | Func::Max => {
                        for (i, p) in a.iter().enumerate() {
                            zeros_of.extend(a[i + 1..].iter().map(|q| c.sub_(p, q)));
                        }
                    }
                    Func::Piecewise => {
                        for pair in a.iter() {
                            if !boundaries(c, &pair.args()[1], &mut zeros_of) {
                                return Ok(Breaks::Unknown);
                            }
                        }
                    }
                    Func::Floor
                    | Func::Ceiling
                    | Func::Frac
                    | Func::Mod
                    | Func::SingularityFunction
                    | Func::LambertW
                    | Func::KroneckerDelta => return Ok(Breaks::Unknown),
                    _ => {}
                }
            }
            _ => {}
        }
    }
    let mut points: Vec<Expr> = vec![];
    for u in zeros_of {
        if !c.has_free_expr(&u, x) {
            continue;
        }
        let zeros = match c.solveset_real_domain(&u, x, interval) {
            Ok(zeros) => zeros,
            Err(Error::NotImplemented(_)) => return Ok(Breaks::Unknown),
            Err(error) => return Err(error),
        };
        match set_kind(&zeros) {
            Some(Compound::EmptySet) => {}
            Some(Compound::FiniteSet) => {
                for zero in c.elements(&zeros) {
                    // Before the first point that is greater.
                    let mut at = points.len();
                    let mut known = false;
                    for (i, p) in points.iter().enumerate() {
                        if p == zero {
                            known = true;
                            break;
                        }
                        match c.is_lt(zero, p) {
                            Some(true) => {
                                at = i;
                                break;
                            }
                            Some(false) => {}
                            None => return Ok(Breaks::Unknown),
                        }
                    }
                    if !known {
                        points.insert(at, zero.clone());
                    }
                }
            }
            _ => return Ok(Breaks::Unknown),
        }
    }
    Ok(Breaks::Points(points))
}

/// Add the differences of the two sides of the relations in `condition`; false
/// if it contains something else.
fn boundaries(c: &Context, condition: &Expr, out: &mut Vec<Expr>) -> bool {
    match condition.node() {
        Node::Special(Special::True | Special::False) => true,
        Node::Compound(Compound::And | Compound::Or | Compound::Not, a) => {
            a.iter().all(|a| boundaries(c, a, out))
        }
        Node::Compound(
            Compound::Equality
            | Compound::Unequality
            | Compound::StrictLessThan
            | Compound::LessThan
            | Compound::StrictGreaterThan
            | Compound::GreaterThan,
            a,
        ) => {
            out.push(c.sub_(&a[0], &a[1]));
            true
        }
        _ => false,
    }
}

/// `e` as it is on a piece without [`breaks`] that contains `inside`: `Abs`,
/// `sign`, and the like by the sign of their argument, a `Piecewise` by its
/// condition.
fn on_piece(c: &Context, e: &Expr, x: &Expr, inside: &Expr) -> Result<Expr> {
    let positive = |u: &Expr| -> Result<Option<bool>> {
        let u = c.subs_(u, x, inside)?;
        let u = facts(&u);
        Ok(if u.positive() == Some(true) {
            Some(true)
        } else if u.negative() == Some(true) {
            Some(false)
        } else {
            None
        })
    };
    c.replace_bottom_up(e, &mut |n| {
        match n.node() {
            Node::Func(Func::DiracDelta, _) => return Ok(Some(c.zero())),
            Node::Func(f @ (Func::Abs | Func::Sign | Func::Heaviside), a) => {
                if let Some(positive) = positive(&a[0])? {
                    return Ok(Some(match (f, positive) {
                        (Func::Abs, true) => a[0].clone(),
                        (Func::Abs, false) => c.neg_(&a[0]),
                        (_, true) => c.one(),
                        (Func::Sign, false) => c.neg_(&c.one()),
                        (_, false) => c.zero(),
                    }));
                }
            }
            // `(u**2)**r`: `(-u)**(2*r)` where `u` is negative.
            Node::Pow([b, r]) => {
                if let Node::Pow([u, k]) = b.node()
                    && facts(k).even() == Some(true)
                    && facts(u).real() == Some(true)
                    && let Some(positive) = positive(u)?
                {
                    let u = if positive { u.clone() } else { c.neg_(u) };
                    return Ok(Some(c.pow_(&u, &c.mul_(vec![k.clone(), r.clone()]))));
                }
            }
            Node::Func(Func::Piecewise, a) => {
                for pair in a.iter() {
                    let [value, condition] = pair.args() else {
                        break;
                    };
                    match c.subs_(condition, x, inside)?.node() {
                        Node::Special(Special::True) => return Ok(Some(value.clone())),
                        Node::Special(Special::False) => {}
                        _ => break,
                    }
                }
            }
            _ => {}
        }
        Ok(None)
    })
}

/// Whether `e` satisfies `predicate` on `interval`, whose [`breaks`] are
/// `points`; `None` if that isn't known.
pub(super) fn monotonicity(
    c: &Context,
    e: &Expr,
    predicate: Monotonic,
    interval: &Expr,
    x: &Expr,
    points: &[Expr],
) -> Result<Option<bool>> {
    let mut known = true;
    let mut ends = vec![c.set_inf(interval)?];
    ends.extend(points.iter().cloned());
    ends.push(c.set_sup(interval)?);
    ends.dedup();
    for ends in ends.windows(2) {
        let piece = c.interval(&ends[0], &ends[1], true, true)?;
        match on_open_piece(c, e, predicate, &piece, x) {
            Ok(Some(true)) => {}
            Ok(Some(false)) => return Ok(Some(false)),
            Ok(None) | Err(Error::NotImplemented(_)) => known = false,
            Err(error) => return Err(error),
        }
    }
    let rises = predicate.rises();
    // `a <= b` where the function must rise.
    let ordered = |a: &Expr, b: &Expr| {
        if rises { c.is_le(a, b) } else { c.is_ge(a, b) }
    };
    for p in points {
        let value = c.subs_(e, x, p)?;
        for (dir, end) in [("-", c.set_inf(interval)?), ("+", c.set_sup(interval)?)] {
            // `p` is itself an end: there is nothing on that side.
            if *p == end {
                continue;
            }
            let limit = match c.limit(e, x, p, dir) {
                Ok(limit) => limit,
                Err(Error::NotImplemented(_)) => {
                    known = false;
                    continue;
                }
                Err(error) => return Err(error),
            };
            let (low, high) = if dir == "-" {
                (&limit, &value)
            } else {
                (&value, &limit)
            };
            match ordered(low, high) {
                Some(true) => {}
                Some(false) => return Ok(Some(false)),
                None => known = false,
            }
        }
    }
    Ok(known.then_some(true))
}

/// [`monotonicity`] on an open interval without breaks.
fn on_open_piece(
    c: &Context,
    e: &Expr,
    predicate: Monotonic,
    piece: &Expr,
    x: &Expr,
) -> Result<Option<bool>> {
    let e = on_piece(
        c,
        e,
        x,
        &c.point_between(&c.set_inf(piece)?, &c.set_sup(piece)?),
    )?;
    let d = c.diff1(&e, x)?;
    if d.is_zero() {
        return Ok(Some(!predicate.is_strict()));
    }
    let zeros = c.solveset_real_domain(&d, x, piece)?;
    let zeros = c.intersect2(piece, &zeros)?;
    if let Some(signs) = signs_between(c, &d, x, piece, &zeros)? {
        return Ok(Some(signs.iter().all(|&sign| sign == predicate.rises())));
    }
    c.monotonicity(&e, predicate, piece, x)
}
