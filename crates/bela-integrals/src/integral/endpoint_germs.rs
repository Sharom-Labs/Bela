//! Real-path endpoint evaluation when a branch or a weaker divergence
//! cannot be read off from a primitive's value as a whole.

use super::IntegralHints;
use crate::Error;
use crate::Result;
use crate::assume::{Fact, facts};
use crate::expr::{Context, Expr, Func, Node, Special};
use crate::prelude::*;
use crate::traverse::post_order;

/// On a finite segment where an affine base is negative, use u = -t²,
/// t > 0, when a logarithm and a square root share its vanishing endpoint.
/// The transformed integral has the correct real-coordinate branch even
/// if the original primitive had a conditional representation at zero.
pub(super) fn negative_log_root(
    c: &Context,
    f: &Expr,
    x: &Expr,
    a: &Expr,
    b: &Expr,
    hints: &IntegralHints,
) -> Result<Option<Expr>> {
    if ![a, b].iter().all(|v| facts(v).real() == Some(true)) {
        return Ok(None);
    }
    let nodes = post_order(std::slice::from_ref(f));
    // The replacement below is structural; do not apply it under a binder.
    if nodes
        .iter()
        .any(|node| crate::build::binder::bound_names(node).map_or(true, |names| !names.is_empty()))
    {
        return Ok(None);
    }
    for log in &nodes {
        let Node::Func(Func::Log, args) = log.node() else {
            continue;
        };
        let [u] = args.as_ref() else {
            continue;
        };
        if !nodes.iter().any(|p| {
            matches!(p.node(), Node::Pow([base, e])
            if base == u && *e == c.half())
        }) {
            continue;
        }
        let Some(line) = c.linear_coeffs(u, std::slice::from_ref(x)) else {
            continue;
        };
        let (slope, offset) = (&line[0], &line[1]);
        if facts(slope).real() != Some(true) || facts(slope).zero() != Some(false) {
            continue;
        }
        let ua = c.subs1(u, x, a)?;
        let ub = c.subs1(u, x, b)?;
        let negative = |e: &Expr| facts(e).negative() == Some(true);
        if !(ua.is_zero() && negative(&ub) || ub.is_zero() && negative(&ua)) {
            continue;
        }
        let t = c.dummy(None, &[(Fact::Positive, true)], None)?;
        let i = c.imaginary_unit();
        let branch_log = c.add2_(
            &c.mul_(vec![c.int(2), c.func_(Func::Log, vec![t.clone()])]),
            &c.mul_(vec![i.clone(), c.pi()]),
        );
        let root = c.pow_(u, &c.half());
        let f = c.xreplace1(
            &c.xreplace1(f, log, &branch_log),
            &root,
            &c.mul_(vec![i, t.clone()]),
        );
        let x_of_t = c.div_(&c.sub_(&c.neg_(&c.pow_(&t, &c.int(2))), offset), slope);
        let f = c.mul_(vec![
            c.subs1(&f, x, &x_of_t)?,
            c.div_(&c.mul_(vec![c.int(-2), t.clone()]), slope),
        ]);
        let to_t = |v| c.pow_(&c.neg_(v), &c.half());
        let held = c.integral_(&f, vec![c.tuple_(vec![t, to_t(&ua), to_t(&ub)])])?;
        return Ok(Some(c.integral_doit(&held, hints)?));
    }
    Ok(None)
}

/// A complex limit's dominant direction can hide slower divergence in the
/// other component. Real-path improper integration needs both components.
pub(super) fn missing_divergence(
    c: &Context,
    anti: &Expr,
    x: &Expr,
    a: &Expr,
    b: &Expr,
    value: &Expr,
) -> Result<Option<Expr>> {
    let unbounded = |v: &Expr| {
        matches!(
            v.node(),
            Node::Special(Special::Infinity | Special::NegativeInfinity)
        )
    };
    if ![a, b].iter().any(|v| unbounded(v))
        || !post_order(std::slice::from_ref(value))
            .iter()
            .any(unbounded)
    {
        return Ok(None);
    }
    // Placing the singularities of a component can take very long.
    let found = bela_par::work::limited(COMPONENT_WORK, || {
        other_component(c, anti, x, (a, b), value)
    });
    let Some((found, _)) = found else {
        let _ = crate::build::take_pending_error();
        return Err(Error::NotImplemented(
            "could not compare the parts of an infinite value".into(),
        ));
    };
    found
}

/// The work that the search for a second infinite component may take.
const COMPONENT_WORK: u64 = 300_000;

fn other_component(
    c: &Context,
    anti: &Expr,
    x: &Expr,
    (a, b): (&Expr, &Expr),
    value: &Expr,
) -> Result<Option<Expr>> {
    let unbounded = |v: &Expr| {
        matches!(
            v.node(),
            Node::Special(Special::Infinity | Special::NegativeInfinity)
        )
    };
    let t = c.dummy(None, &[(Fact::Real, true)], None)?;
    let anti = c.subs1(anti, x, &t)?;
    let Some((re, im)) = c.as_real_imag(&anti, true, None) else {
        return Ok(None);
    };
    let Some((old_re, old_im)) = c.as_real_imag(value, true, None) else {
        return Ok(None);
    };
    let (missing, present, missing_is_real) = match (unbounded(&old_re), unbounded(&old_im)) {
        (false, true) => (re, old_im, true),
        (true, false) => (im, old_re, false),
        _ => return Ok(None),
    };
    let Ok(other) = c.eval_interval(&missing, &t, Some(a), Some(b)) else {
        return Ok(None);
    };
    if !unbounded(&other) {
        return Ok(None);
    }
    let (re, im) = if missing_is_real {
        (other, present)
    } else {
        (present, other)
    };
    Ok(Some(c.add2_(&re, &c.mul_(vec![c.imaginary_unit(), im]))))
}
