//! The value of a derivative at a point where its formula is singular but
//! the function is not: `sinc(x)` is 1 at 0, yet its derivative's formula
//! `cos(x)/x - sin(x)/x**2` gives nan there, while the derivative is 0.
//!
//! The rule used is the corollary of the mean value theorem: if f is
//! continuous at a real point p and differentiable near it, and f′(x) has a
//! finite limit L as x → p from both sides, then f′(p) exists and is L.
//! Applied k times it gives f⁽ᵏ⁾(p) from the limits of f′, …, f⁽ᵏ⁾. Each
//! step is checked; when one cannot be confirmed the naive value is kept.
use bela_core::assume::facts;
use bela_core::traverse::has_where;
use bela_core::{Compound, Context, Expr, Node, Result, Special};

/// Whether `e` contains nan or complex infinity (no value).
pub fn is_undefined(e: &Expr) -> bool {
    has_where(e, |node| {
        matches!(
            node.node(),
            Node::Special(Special::NaN | Special::ComplexInfinity)
        )
    })
}

/// Whether `e` is a finite constant the engine computed (no infinities,
/// unevaluated limits or accumulation bounds).
fn is_finite_constant(e: &Expr) -> bool {
    e.is_constant()
        && !e.has_accum()
        && !has_where(e, |node| {
            matches!(
                node.node(),
                Node::Special(
                    Special::NaN
                        | Special::ComplexInfinity
                        | Special::Infinity
                        | Special::NegativeInfinity
                ) | Node::Compound(Compound::Limit, _)
            )
        })
}

/// The limit of `e` as `x` → `point` from both sides, when both are the
/// same finite constant.
fn two_sided_limit(cx: &Context, e: &Expr, x: &Expr, point: &Expr) -> Result<Option<Expr>> {
    let right = cx.limit(e, x, point, "+")?;
    if !is_finite_constant(&right) {
        return Ok(None);
    }
    let left = cx.limit(e, x, point, "-")?;
    Ok((left == right).then_some(right))
}

/// The `order`-th derivative of `f` (in `x`) at `point`, given `naive`,
/// the derivative's formula with `point` substituted. When `naive` has no
/// value (nan or complex infinity) but `f` has a finite value at the real
/// constant `point`, is continuous there, and each derivative up to
/// `order` has a finite two-sided limit there, the last limit is the
/// derivative. Otherwise `naive` is returned unchanged.
pub fn derivative_at_point(
    cx: &Context,
    f: &Expr,
    x: &Expr,
    order: usize,
    point: &Expr,
    naive: Expr,
) -> Result<Expr> {
    if order == 0
        || !is_undefined(&naive)
        || !point.is_constant()
        || facts(point).real() != Some(true)
        || facts(point).finite() != Some(true)
    {
        return Ok(naive);
    }
    // Errors from the limit engine mean "not confirmed", never a failure
    // of the caller's request: the naive value stands.
    Ok(removable_limit(cx, f, x, order, point)
        .ok()
        .flatten()
        .unwrap_or(naive))
}

fn removable_limit(
    cx: &Context,
    f: &Expr,
    x: &Expr,
    order: usize,
    point: &Expr,
) -> Result<Option<Expr>> {
    let value = cx.subs(f, x, point)?;
    if !is_finite_constant(&value) {
        return Ok(None);
    }
    match two_sided_limit(cx, f, x, point)? {
        Some(limit) if limit == value => {}
        _ => return Ok(None),
    }
    let mut current = f.clone();
    let mut last = None;
    for _ in 0..order {
        current = cx.diff1(&current, x)?;
        let Some(limit) = two_sided_limit(cx, &current, x, point)? else {
            return Ok(None);
        };
        last = Some(limit);
    }
    Ok(last)
}
