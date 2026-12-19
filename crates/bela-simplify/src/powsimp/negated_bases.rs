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

pub(super) fn combine(ctx: &Context, powers: &mut Vec<(Expr, Expr)>) {
    let snapshot = powers.clone();
    let minus_one = ctx.int(-1);
    for (base, exponent) in snapshot {
        let negative = ctx.neg_(&base);
        if matches!(base.node(), Node::Symbol(_) | Node::Add(_))
            && Context::ins(powers, &negative).is_some()
            && Context::ins(powers, &base).is_some()
            && (facts(&base).positive().is_some() || facts(&exponent).integer() == Some(true))
        {
            let sign_exponent = if facts(&exponent).integer() == Some(true)
                || facts(&base).negative() == Some(true)
            {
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
