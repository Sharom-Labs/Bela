//! Powers and logarithms of a base that passes zero again and again.

use super::*;
use crate::calculus::accumbounds::{bounds, is_accum};
use num_traits::Signed;

/// Whether `value`, found for the limit of `e`, can't be relied on: `e` has a
/// logarithm or a power whose base passes zero again and again next to the
/// point. These have no order beside other terms, and no value there. Bounds
/// still enclose it, unless they are infinite and other terms depend on `x`.
/// `None` as the value asks whether `e` has one at all.
pub(in crate::asymptotic::limits) fn is_unfounded(
    c: &Context,
    value: Option<&Expr>,
    e: &Expr,
    x: &Expr,
    at: &Expr,
    dir: &str,
) -> Result<bool> {
    if !may_pass_zero(e, x)
        || (*at != c.oo() && facts(at).real() != Some(true))
        || !matches!(dir, "+" | "-")
    {
        return Ok(false);
    }
    if let Some(value) = value
        && is_accum(value)
    {
        let (low, high) = bounds(value);
        if finite(low) == Some(true) && finite(high) == Some(true) {
            return Ok(false);
        }
    }
    let side = Side::new(c, x, at, dir)?;
    if !side.is_unfounded(value, e)? {
        return Ok(false);
    }
    // A jump that is decided may take the power with it.
    let (Replaced::All(part) | Replaced::Partly(part)) = replace(c, e, x, at, dir)?;
    Ok(part == *e || side.is_unfounded(value, &part)?)
}

/// The logarithm's argument, or the base and the exponent of a power.
fn parts<'a>(node: &'a Expr, x: &Expr) -> Option<(&'a Expr, Option<&'a Expr>)> {
    match node.node() {
        Node::Func(Func::Log, a) if a.len() == 1 => Some((&a[0], None)),
        Node::Pow([base, power]) if has(power, x) => Some((base, Some(power))),
        _ => None,
    }
}

fn may_pass_zero(e: &Expr, x: &Expr) -> bool {
    crate::traverse::any_post_order(std::slice::from_ref(e), |n| {
        parts(n, x).is_some_and(|(base, _)| jumps(base, x) || oscillates(base, x))
    })
}

/// Bounds, or a sum or a multiple of them.
fn encloses(value: &Expr) -> bool {
    let has_bounds = |e: &Expr| crate::traverse::any_post_order(std::slice::from_ref(e), is_accum);
    match value.node() {
        Node::Add(args) | Node::Mul(args) => {
            args.iter().any(is_accum) && args.iter().all(|a| is_accum(a) || !has_bounds(a))
        }
        _ => is_accum(value),
    }
}

impl Side<'_> {
    fn is_unfounded(&self, value: Option<&Expr>, e: &Expr) -> Result<bool> {
        let Side { c, x, .. } = *self;
        let bounded = value.is_some_and(encloses);
        for node in post_order(std::slice::from_ref(e)) {
            if !self.passes_zero(&node)? {
                continue;
            }
            let rest = c.xreplace_one(e, &ExprMap::from_iter([(node, c.new_dummy(None, &[]))]));
            let sure = bounded
                && (!has(&rest, x)
                    || (value.is_some_and(|v| is_accum(v) && zero(bounds(v).0) == Some(true))
                        && self.is_nonnegative(e)?));
            if !sure {
                return Ok(true);
            }
        }
        Ok(false)
    }
    /// Whether `e` is shown to be real and at least zero.
    fn is_nonnegative(&self, e: &Expr) -> Result<bool> {
        if self.range(e)?.is_some_and(|(low, _)| !low.is_negative()) {
            return Ok(true);
        }
        let near = self.c.subs1(e, self.x, &self.near)?;
        if facts(&near).nonnegative() == Some(true) {
            return Ok(true);
        }
        Ok(match e.node() {
            Node::Add(args) | Node::Mul(args) => {
                for a in args {
                    if !self.is_nonnegative(a)? {
                        return Ok(false);
                    }
                }
                true
            }
            Node::Pow([base, power]) => self.is_real(power)? && self.is_nonnegative(base)?,
            Node::Func(Func::Exp, a) => self.is_real(&a[0])?,
            _ => false,
        })
    }
    /// Whether `node` is a logarithm or a power with a varying exponent,
    /// of a base that isn't shown to stay away from zero.
    fn passes_zero(&self, node: &Expr) -> Result<bool> {
        let Some((base, power)) = parts(node, self.x) else {
            return Ok(false);
        };
        if jumps(base, self.x) {
            let Some(power) = power else {
                return Ok(false);
            };
            return Ok(!self.is_above_zero(base)?
                && self.tends_to(base)?.is_none()
                && self
                    .tends_to(power)?
                    .is_some_and(|v| finite(&v) == Some(true)));
        }
        if !oscillates(base, self.x) {
            return Ok(false);
        }
        if let Some(power) = power
            && self
                .limit(power)?
                .is_some_and(|v| finite(&v) == Some(true) && !is_accum(&v))
        {
            return Ok(false);
        }
        Ok(self
            .limit(base)?
            .is_some_and(|v| is_accum(&v) && positive(bounds(&v).0) != Some(true)))
    }
}
