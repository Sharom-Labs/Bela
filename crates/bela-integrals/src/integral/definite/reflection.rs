//! `x` times a function that is the same from both ends of the range.
//!
//! With `y = a + b - x` for `x`, the integral of `x*g(x)` over `a..b` is half of
//! that of `(a + b)*g(x)`, if `g(y) = g(x)`.
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

use super::mellin::Found;
use super::{TRIGONOMETRIC, beta, exponentials, illegal, settled};
use crate::assume::facts;
use crate::build::simplify_settings::SimplifyOpts;
use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Node};
use crate::has;
use crate::hash::ExprMap;
use crate::integral::IntegralHints;
use crate::integral::doit::IntegralDoitContext;
use crate::traverse::post_order;

pub(super) fn integrate(
    c: &Context,
    f: &Expr,
    x: &Expr,
    a: &Expr,
    b: &Expr,
) -> Result<Option<Found>> {
    if facts(a).finite() != Some(true) || facts(b).finite() != Some(true) {
        return Ok(None);
    }
    let Some((g, rest)) = linear(c, f, x)? else {
        return Ok(None);
    };
    let ends = c.add_(vec![a.clone(), b.clone()]);
    let other = c.sub_(&ends, x);
    let mirrored = |e: &Expr| c.subs_(e, x, &other);
    let difference = c.sub_(&mirrored(&g)?, &g);
    if !difference.is_zero() && !c.simplify(&difference, SimplifyOpts::default())?.is_zero() {
        return Ok(None);
    }
    let twice = c.add_(vec![c.mul_(vec![ends, g]), rest.clone(), mirrored(&rest)?]);
    let even = c.div_(&twice, &c.int(2));
    if even.is_zero() {
        return Ok(Some(Found {
            value: even,
            conditions: vec![],
        }));
    }
    for method in [beta::integrate, exponentials::integrate] {
        if let Some(found) = settled(method(c, &even, x, a, b))? {
            return Ok(Some(found));
        }
    }
    if c.free_symbols(&even).iter().any(|s| s != x) {
        return Ok(None);
    }
    let limits = c.tuple_(vec![x.clone(), a.clone(), b.clone()]);
    let integral = c.limits_new_(Compound::Integral, &even, vec![limits], 1)?;
    let value = c.integral_doit(&integral, &IntegralHints::default())?;
    Ok((!illegal(&value)).then_some(Found {
        value,
        conditions: vec![],
    }))
}

/// `(g, h)` for `f = x*g + h`, where `x` is only in trigonometric functions of
/// `g` and `h`, and `g` isn't zero.
fn linear(c: &Context, f: &Expr, x: &Expr) -> Result<Option<(Expr, Expr)>> {
    let y = c.dummy(Some("y"), &[], None)?;
    let mut hidden: ExprMap<Expr> = ExprMap::default();
    let mut shown: ExprMap<Expr> = ExprMap::default();
    for e in post_order(std::slice::from_ref(f)) {
        if let Node::Func(g, u) = e.node()
            && TRIGONOMETRIC.contains(g)
            && has(&u[0], x)
        {
            let s = c.dummy(Some("s"), &[], None)?;
            shown.insert(s.clone(), e.clone());
            hidden.insert(e, s);
        }
    }
    if hidden.is_empty() {
        return Ok(None);
    }
    let f = c.xreplace_one(
        &c.xreplace_one(f, &hidden),
        &ExprMap::from_iter([(x.clone(), y.clone())]),
    );
    let slope = c.diff1(&f, &y)?;
    if slope.is_zero() || has(&slope, &y) {
        return Ok(None);
    }
    let rest = c.subs_(&f, &y, &c.zero())?;
    if illegal(&rest) {
        return Ok(None);
    }
    let back = |e: &Expr| c.xreplace_one(e, &shown);
    Ok(Some((back(&slope), back(&rest))))
}
