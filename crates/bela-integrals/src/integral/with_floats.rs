//! Integrals with Floats, by way of the exact numbers they stand for.
#[allow(unused_imports)]
use crate::prelude::*;

use super::IntegralHints;
use super::doit::IntegralDoitContext;
use crate::decimals::{WORK, as_they_are, exact, exact_whole, plain_conditions, without_floats};
use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Func, Node};
use crate::rule_based::verify::{same_value, wrong_everywhere};
use crate::traverse::post_order;
use crate::{has, is_integral};

/// The least work for the value with Floats throughout, next to four times that
/// of the exact value.
const FLOATS: u64 = 500_000;

/// Whether no integral is left in `e`.
fn solved(e: &Expr) -> bool {
    !post_order(std::slice::from_ref(e)).iter().any(is_integral)
}

/// An integral that is left as it is, with constant factors in front. `None` if
/// the only one is the content 1.0 that every polynomial with Floats has.
pub(super) fn without_content(c: &Context, integral: &Expr) -> Result<Option<Expr>> {
    let factored = c.factor(integral, &[])?;
    let only_one = matches!(factored.node(), Node::Mul(t)
        if t.iter().any(crate::decimals::is_nearly_one));
    Ok((!only_one).then_some(factored))
}

/// The integral `e` with limits, with Floats in the integrand or the limits: the
/// methods for them lose residues and limits to rounding errors. `None` without
/// Floats, and when the exact integral stays as it is.
pub(super) fn definite(c: &Context, e: &Expr, hints: &IntegralHints) -> Option<Expr> {
    let decimals = exact_whole(c, e)?;
    let (value, used) = bela_par::work::limited(WORK, || c.integral_doit(&decimals.exact, hints));
    let found = value.ok().zip(used);
    let _ = crate::build::take_pending_error();
    let (value, used) = found?;
    if crate::undefined(&value) {
        return Some(value);
    }
    if !solved(&value) {
        return conditional(c, e, &decimals.exact, &value, |v| decimals.rounded(c, v));
    }
    let rounded = decimals.rounded(c, &value)?;
    // With Floats throughout, the value has them wherever SymPy has: taken when it
    // is the same number.
    let (floats, used) = bela_par::work::limited(FLOATS.max(4 * used), || {
        as_they_are(|| c.integral_doit(e, hints))
    });
    let failed = crate::build::take_pending_error().is_some();
    let same = |v: &Expr| {
        !failed && used.is_some() && solved(v) && !crate::undefined(v) && same_value(c, &value, v)
    };
    Some(floats.ok().filter(same).unwrap_or(rounded))
}

/// A value under a condition, where the integral itself is the other case.
fn conditional(
    c: &Context,
    e: &Expr,
    exact: &Expr,
    value: &Expr,
    rounded: impl Fn(&Expr) -> Option<Expr>,
) -> Option<Expr> {
    if !matches!(value.node(), Node::Func(Func::Piecewise, _)) {
        return None;
    }
    let held = c.dummy(Some("held"), &[], None).ok()?;
    let value = c.xreplace_one(
        value,
        &[(exact.clone(), held.clone())].into_iter().collect(),
    );
    if !solved(&value) {
        return None;
    }
    let value = rounded(&value)?;
    Some(c.xreplace_one(&value, &[(held, e.clone())].into_iter().collect()))
}

/// An antiderivative of `f` by `methods`: of its exact form where it has Floats,
/// since the methods do better with exact numbers, and some of them are wrong
/// with Floats. One without a value is none.
pub(super) fn antiderivative(
    c: &Context,
    f: &Expr,
    x: &Expr,
    methods: impl Fn(&Expr) -> Result<Option<Expr>>,
) -> Result<Option<Expr>> {
    let usable =
        |f: &Expr| methods(f).map(|a| a.filter(|a| !crate::undefined(a) || crate::undefined(f)));
    let Some(decimals) = exact(c, f, x) else {
        return usable(f);
    };
    let (answer, used) = bela_par::work::limited(WORK, || usable(&decimals.exact));
    let right = |f: &Expr, a: &Expr| {
        !decimals.can_be_checked() || !wrong_everywhere(c, f, x, &without_floats(c, a))
    };
    if let Ok(Some(a)) = answer
        && used.is_some()
        && solved(&a)
        && let Some(a) = decimals.rounded(c, &a)
        && right(&decimals.exact, &a)
    {
        return Ok(Some(decimals.whole(c, a)));
    }
    let _ = crate::build::take_pending_error();
    let found = usable(f)?.map(|a| plain_conditions(c, &a));
    // Not the integral itself with rounded coefficients, unless it is known to
    // have no elementary answer.
    let unchanged = |a: &Expr| {
        matches!(a.node(), Node::Compound(Compound::Integral, _))
            || matches!(a.node(), Node::Mul(t) if t.iter().all(|t| is_integral(t) || !has(t, x)))
    };
    Ok(found.filter(|a| {
        if solved(a) {
            right(&without_floats(c, f), a)
        } else {
            !unchanged(a)
        }
    }))
}
