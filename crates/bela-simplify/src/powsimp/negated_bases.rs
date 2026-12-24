//! Powsimp's base/negated-base exponent transfer, including self-negation.
use super::*;
#[allow(unused_imports)]
use crate::prelude::*;

// Python `powers[target] += powers.pop(source)` fetches the old target
// before popping the source. If both keys are equal, it reinserts that key
// with twice the exponent; it neither skips the merge nor indexes a removed
// entry. Preserve dict reinsertion order as well as the arithmetic.
fn transfer(ctx: &Context, powers: &mut Vec<(Expr, Expr)>, target: &Expr, source: &Expr) -> Expr {
    let target_index = Context::ins(powers, target).unwrap();
    let old = powers[target_index].1.clone();
    let index = Context::ins(powers, source).unwrap();
    let value = powers.remove(index).1;
    let sum = ctx.add_(vec![old, value.clone()]);
    match Context::ins(powers, target) {
        Some(index) => powers[index].1 = sum,
        None => powers.push((target.clone(), sum)),
    }
    value
}

/// The base that takes the exponent of the other one, for `base` and
/// `-base` with a power `exponent` of `base`: `(-b)**s` is `(-1)**s * b**s`
/// for all `s` only when the argument of `b` is in `(-pi, 0]`. `None` when
/// the side is not known.
fn moves_into_negative(ctx: &Context, base: &Expr, exponent: &Expr) -> Option<bool> {
    let known = facts(base);
    if facts(exponent).integer() == Some(true) || known.extended_nonpositive() == Some(true) {
        return Some(true);
    }
    if known.positive() == Some(true) {
        return Some(false);
    }
    if known.extended_real() != Some(false) || known.finite() != Some(true) {
        return None;
    }
    let (_, imaginary) = ctx.as_real_imag_pub(base).ok()?;
    let side = facts(&imaginary);
    if side.negative() == Some(true) {
        Some(false)
    } else if side.positive() == Some(true) {
        Some(true)
    } else {
        None
    }
}

pub(super) fn combine(ctx: &Context, powers: &mut Vec<(Expr, Expr)>) {
    let snapshot = powers.clone();
    let minus_one = ctx.int(-1);
    for (base, exponent) in snapshot {
        let negative = ctx.neg_(&base);
        if matches!(base.node(), Node::Symbol(_) | Node::Add(_))
            && Context::ins(powers, &negative).is_some()
            && Context::ins(powers, &base).is_some()
            && let Some(into_negative) = moves_into_negative(ctx, &base, &exponent)
        {
            let sign_exponent = if into_negative {
                transfer(ctx, powers, &negative, &base);
                exponent
            } else {
                transfer(ctx, powers, &base, &negative)
            };
            match Context::ins(powers, &minus_one) {
                Some(index) => {
                    powers[index].1 = ctx.add_(vec![powers[index].1.clone(), sign_exponent])
                }
                None => powers.push((minus_one.clone(), sign_exponent)),
            }
        }
    }
}
