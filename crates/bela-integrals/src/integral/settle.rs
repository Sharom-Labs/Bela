//! What follows a definite integral that the quadrature contradicts.
//!
//! The antiderivative was read off on the wrong side of a branch cut, jumps
//! inside of the range, or belongs to other parameters. The integral is then
//! tried again in forms that avoid these, and else stays as it is.

#[allow(unused_imports)]
use crate::prelude::*;

use crate::assume::{Fact, facts};
use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::hash::ExprMap;
use crate::integration::{Singular, singular_points};
use crate::is_integral;
use crate::traverse::post_order;

use super::IntegralHints;
use super::definite::check::{Verdict, always_right, verdict};
use super::definite::{number, quadrature};

/// At most so many points inside of the range are taken apart.
const POINTS: usize = 4;

/// Whether the quadrature contradicts the `value` of `Integral(f, limit)`.
pub(super) fn is_wrong(c: &Context, f: &Expr, limit: &Expr, value: &Expr) -> Result<bool> {
    let [x, a, b] = limit.args() else {
        return Ok(false);
    };
    Ok(verdict(c, f, x, (a, b), value)? == Verdict::Wrong)
}

/// For an infinite real `value` of an integral of a complex function, the right
/// one if its finite imaginary part is wrong: a limit of `log(x - I)` at `-oo`
/// has lost it. `None` where nothing is wrong, and the integral itself in the
/// inner `Option` where the right part isn't known.
pub(super) fn beside_infinity(
    c: &Context,
    f: &Expr,
    limit: &Expr,
    value: &Expr,
    hints: &IntegralHints,
) -> Result<Option<Option<Expr>>> {
    let infinite = |e: &&Expr| {
        matches!(
            e.node(),
            Node::Special(Special::Infinity | Special::NegativeInfinity)
        )
    };
    let terms = match value.node() {
        Node::Add(terms) => &terms[..],
        _ => std::slice::from_ref(value),
    };
    let ([x, a, b], Some(term)) = (limit.args(), terms.iter().find(infinite)) else {
        return Ok(None);
    };
    let real = |e: &Expr| facts(e).extended_real() == Some(true);
    if !real(a) || !real(b) || c.free_symbols(f).iter().any(|s| s != x) {
        return Ok(None);
    }
    let line = c.dummy(None, &[(Fact::Real, true)], None)?;
    let on_line = c.xreplace1(f, x, &line);
    if super::doit::real_where_finite(&on_line) {
        let right = super::doit::infinite_part(value.clone());
        return Ok((right != *value).then_some(Some(right)));
    }
    if !crate::has_node(&on_line, |n| *n == c.imaginary_unit()) {
        return Ok(None);
    }
    let Some((_, part)) = c.as_real_imag(&on_line, true, None) else {
        return Ok(None);
    };
    let rest = c.add_(terms.iter().filter(|t| *t != term).cloned().collect());
    let Some(given) = number(c, &rest) else {
        return Ok(None);
    };
    let differs = |im: f64| -> Option<bool> {
        let (low, high, sign) = match c.is_lt(a, b)? {
            true => (a, b, 1.0),
            false => (b, a, -1.0),
        };
        let (sum, size) = quadrature::integral(c, &part, &line, low, high)?;
        Some((sum.re * sign - im).abs() > 1e-6 * size.max(1.0))
    };
    if differs(given.im) != Some(true) {
        return Ok(None);
    }
    let right = integral(c, &part, &line, (a, b), hints)?.filter(|right| {
        number(c, right).is_some_and(|z| z.im == 0.0 && differs(z.re) == Some(false))
    });
    Ok(Some(right.map(|right| {
        let right = c.mul_(vec![c.imaginary_unit(), right]);
        c.add_(vec![term.clone(), right])
    })))
}

/// The integral in another way, where the usual one gave a wrong value.
pub(super) fn again(
    c: &Context,
    f: &Expr,
    limit: &Expr,
    hints: &IntegralHints,
) -> Result<Option<Expr>> {
    let [x, a, b] = limit.args() else {
        return Ok(None);
    };
    let ways = [
        without_meijerg,
        reflected,
        in_parts,
        for_positive_parameters,
    ];
    for way in ways {
        let found = match way(c, f, x, (a, b), hints) {
            Ok(found) => found,
            Err(e) if crate::methods::has_given_up(&e, f) => {
                let _ = crate::build::take_pending_error();
                None
            }
            Err(e) => return Err(e),
        };
        if let Some(value) = found
            && always_right(c, f, x, (a, b), &value)?
        {
            return Ok(Some(value));
        }
    }
    Ok(None)
}

/// Whether the antiderivative `anti` may jump on the real line, at the poles of
/// a tangent in an arctangent or a logarithm, where it isn't known whether the
/// `ends` of the range are there.
pub(super) fn jumps_on_real_line(
    c: &Context,
    anti: &Expr,
    x: &Expr,
    ends: &[Expr],
) -> Result<bool> {
    if facts(x).extended_real() == Some(true)
        || ends.iter().all(|e| unknown_symbols(c, e).is_empty())
            && ends.iter().any(|e| crate::has(e, &c.imaginary_unit()))
        || ends.iter().any(|e| facts(e).extended_real() == Some(false))
    {
        return Ok(false);
    }
    let tangent =
        |e: &Expr| matches!(e.node(), Node::Func(Func::Tan | Func::Cot, _)) && crate::has(e, x);
    let in_logarithm =
        |e: &Expr| matches!(e.node(), Node::Func(Func::Log, _)) && crate::has_node(e, tangent);
    if crate::has_node(anti, in_logarithm) {
        return Ok(true);
    }
    let line = c.dummy(None, &[(Fact::Real, true)], None)?;
    let there = c.xreplace1(anti, x, &line);
    Ok(c.atan_tan_continuity(&there, &line)? != there)
}

/// The symbols in `e` that may be real or not.
fn unknown_symbols(c: &Context, e: &Expr) -> Vec<Expr> {
    let mut symbols: Vec<Expr> = c
        .free_symbols(e)
        .into_iter()
        .filter(|s| facts(s).extended_real().is_none())
        .collect();
    symbols.sort_by_cached_key(crate::order::sort_key);
    symbols
}

/// The value of `Integral(f, limit)` for real symbols in the ends of the range,
/// and the condition that they are real. `None` if there is no value, or if all
/// of them are known to be real.
pub(super) fn for_real_ends(
    c: &Context,
    f: &Expr,
    limit: &Expr,
    hints: &IntegralHints,
) -> Result<Option<(Expr, Expr)>> {
    let [x, a, b] = limit.args() else {
        return Ok(None);
    };
    let (mut there, mut back) = (ExprMap::<Expr>::default(), ExprMap::<Expr>::default());
    let mut conditions = vec![];
    for s in [a, b].into_iter().flat_map(|e| unknown_symbols(c, e)) {
        if !there.contains_key(&s) {
            let real = c.dummy(None, &[(Fact::Real, true)], None)?;
            conditions.push(c.relational(Compound::Equality, &c.im_(&s), &c.zero())?);
            back.insert(real.clone(), s.clone());
            there.insert(s, real);
        }
    }
    if there.is_empty() {
        return Ok(None);
    }
    let [f, x, a, b] = [f, x, a, b].map(|e| c.xreplace_one(e, &there));
    let limits = c.tuple(&[x, a, b])?;
    let mut value = c.limits_new_(Compound::Integral, &f, vec![limits], 1)?;
    if is_integral(&value) {
        value = c.integral_doit(&value, hints)?;
    }
    // Pieces with conditions of their own may have an integral in the last one.
    if is_integral(&value) {
        return Ok(None);
    }
    let condition = c.and_or(true, conditions)?;
    Ok(Some((c.xreplace_one(&value, &back), condition)))
}

/// `Integral(f, (x, a, b))` by the methods of `hints`, unless it stays.
fn integral(
    c: &Context,
    f: &Expr,
    x: &Expr,
    (a, b): (&Expr, &Expr),
    hints: &IntegralHints,
) -> Result<Option<Expr>> {
    let limits = c.tuple(&[x.clone(), a.clone(), b.clone()])?;
    let i = c.limits_new_(Compound::Integral, f, vec![limits], 1)?;
    let value = if is_integral(&i) {
        c.integral_doit(&i, hints)?
    } else {
        i
    };
    let open = post_order(std::slice::from_ref(&value))
        .iter()
        .any(is_integral);
    Ok((!open).then_some(value))
}

fn without_meijerg(
    c: &Context,
    f: &Expr,
    x: &Expr,
    range: (&Expr, &Expr),
    hints: &IntegralHints,
) -> Result<Option<Expr>> {
    let mut hints = hints.clone();
    hints.meijerg = Some(false);
    integral(c, f, x, range, &hints)
}

/// With `-x` for an `x` that isn't positive: the methods know powers and
/// special functions on the positive axis best.
fn reflected(
    c: &Context,
    f: &Expr,
    x: &Expr,
    (a, b): (&Expr, &Expr),
    hints: &IntegralHints,
) -> Result<Option<Expr>> {
    if [a, b]
        .iter()
        .any(|e| facts(e).extended_nonpositive() != Some(true))
    {
        return Ok(None);
    }
    let t = c.dummy(None, &[], None)?;
    let g = c.subs_(f, x, &c.neg_(&t))?;
    integral(c, &g, &t, (&c.neg_(b), &c.neg_(a)), hints)
}

/// From one singular point of the integrand to the next, and to zero, where
/// roots and logarithms of `x` have their branch points.
fn in_parts(
    c: &Context,
    f: &Expr,
    x: &Expr,
    (a, b): (&Expr, &Expr),
    hints: &IntegralHints,
) -> Result<Option<Expr>> {
    let (low, high, back) = match c.is_lt(a, b) {
        Some(true) => (a, b, false),
        _ if c.is_lt(b, a) == Some(true) => (b, a, true),
        _ => return Ok(None),
    };
    let mut points = match singular_points(c, f, x, [low, high]) {
        Singular::Points(points, _) => points,
        Singular::Divergent => return Ok(None),
    };
    let zero = c.zero();
    if c.is_lt(low, &zero) == Some(true)
        && c.is_lt(&zero, high) == Some(true)
        && !points.contains(&zero)
    {
        let after = points
            .iter()
            .position(|p| c.is_lt(&zero, p) == Some(true))
            .unwrap_or(points.len());
        points.insert(after, zero);
    }
    if points.is_empty() || points.len() > POINTS {
        return Ok(None);
    }
    points.push(high.clone());
    let mut parts = vec![];
    let mut from = low.clone();
    for to in points {
        let Some(part) = integral(c, f, x, (&from, &to), hints)? else {
            return Ok(None);
        };
        parts.push(part);
        from = to;
    }
    let value = c.add_(parts);
    Ok(Some(if back { c.neg_(&value) } else { value }))
}

/// For parameters of which nothing is known, the value for positive ones: it
/// holds for the others as well where it is an analytic function of them.
fn for_positive_parameters(
    c: &Context,
    f: &Expr,
    x: &Expr,
    (a, b): (&Expr, &Expr),
    hints: &IntegralHints,
) -> Result<Option<Expr>> {
    let (mut there, mut back) = (ExprMap::<Expr>::default(), ExprMap::<Expr>::default());
    for s in [f, a, b].into_iter().flat_map(|e| c.free_symbols(e)) {
        if s != *x
            && matches!(s.node(), Node::Symbol(s) if s.given().is_empty())
            && !there.contains_key(&s)
        {
            let p = c.dummy(None, &[(Fact::Positive, true)], None)?;
            back.insert(p.clone(), s.clone());
            there.insert(s, p);
        }
    }
    if there.is_empty() {
        return Ok(None);
    }
    let [f, a, b] = [f, a, b].map(|e| c.xreplace_one(e, &there));
    let value = integral(c, &f, x, (&a, &b), hints)?;
    Ok(value.map(|value| c.xreplace_one(&value, &back)))
}
