//! Integrals with Floats, by way of the exact numbers they stand for.
#[allow(unused_imports)]
use crate::prelude::*;

use super::IntegralHints;
use super::doit::IntegralDoitContext;
use crate::decimals::{
    WORK, as_they_are, exact, exact_whole, float_one, has_float, plain_conditions, without_floats,
};
use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Func, Node};
use crate::rule_based::choose::size;
use crate::rule_based::verify::{
    antiderivative as antiderivative_is_right, same_value, wrong_everywhere,
};
use crate::traverse::post_order;
use crate::{has, is_integral};
use bela_par::work::as_limit;

/// The least work for the answer with Floats throughout, next to a small multiple
/// of that of the exact one.
const FLOATS: u64 = 500_000;

/// The work to find the content of an integral that stays as it is.
const FACTORS: u64 = 1_000_000;

/// The largest number in an exponent of an integral to factor.
const HIGH: f64 = 30.0;

/// Whether no integral is left in `e`.
fn solved(e: &Expr) -> bool {
    !post_order(std::slice::from_ref(e)).iter().any(is_integral)
}

/// Whether `e` is a dense polynomial of a high degree in its exponentials:
/// `exp(40*x - 900)` is one in `exp(x)` and in `E`.
fn high_exponentials(e: &Expr) -> bool {
    let high = |e: &Expr| e.as_number().is_some_and(|n| n.to_f64().abs() > HIGH);
    post_order(std::slice::from_ref(e)).iter().any(|n| {
        use Func::{Cosh, Exp, Sech, Sinh, Tanh};
        matches!(n.node(), Node::Func(Exp | Sinh | Cosh | Tanh | Sech, a)
            if post_order(std::slice::from_ref(&a[0])).iter().any(high))
    })
}

/// An integral that is left as it is, with constant factors in front. `None` if
/// the only one is the content 1.0 that every polynomial with Floats has.
pub(super) fn without_content(c: &Context, integral: &Expr) -> Result<Option<Expr>> {
    if high_exponentials(integral) {
        return Ok(None);
    }
    let Some(factored) = crate::rule_based::within(FACTORS, || c.factor(integral, &[])) else {
        return Ok(None);
    };
    let factored = factored?;
    let only_one = matches!(factored.node(), Node::Mul(t)
        if t.iter().any(crate::decimals::is_nearly_one));
    Ok((!only_one).then_some(factored))
}

/// The integral `e` with limits, with Floats in the integrand or the limits: the
/// methods for them lose residues and limits to rounding errors. `None` without
/// Floats, and when the exact integral stays as it is.
pub(super) fn definite(c: &Context, e: &Expr, hints: &IntegralHints) -> Option<Expr> {
    let decimals = exact_whole(c, e)?;
    let found = bela_par::work::limited(WORK, || c.integral_doit(&decimals.exact, hints));
    let _ = crate::build::take_pending_error();
    let (value, used) = found?;
    let value = value.ok()?;
    if crate::undefined(&value) {
        return Some(value);
    }
    if !solved(&value) {
        return conditional(c, e, &decimals.exact, &value, |v| decimals.rounded(c, v));
    }
    let rounded = decimals.rounded(c, &value)?;
    // With Floats throughout, the value has them wherever SymPy has: taken when it
    // is the same number.
    let floats = bela_par::work::limited(FLOATS.max(as_limit(4 * used)), || {
        as_they_are(|| c.integral_doit(e, hints))
    });
    let failed = crate::build::take_pending_error().is_some();
    let same = |v: &Expr| !failed && solved(v) && !crate::undefined(v) && same_value(c, &value, v);
    let floats = floats.and_then(|(floats, _)| floats.ok());
    Some(floats.filter(same).unwrap_or(rounded))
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

/// The antiderivative `answer` of `f` by way of exact numbers, or that of
/// `methods` for the Floats as they are where `answer` has lost all of them:
/// nothing in `cosh(x)` shows where the 1.0 of `sinh(1.0*x)` belongs. At last
/// one is put in front, as `1.0*log(cosh(x))`: Floats give Floats.
pub(crate) fn with_its_floats(
    c: &Context,
    f: &Expr,
    x: &Expr,
    answer: Expr,
    methods: impl FnOnce(&Expr) -> Option<Expr>,
) -> Expr {
    if has_float(&answer) {
        return answer;
    }
    let found = bela_par::work::limited(FLOATS, || {
        let found = as_they_are(|| methods(f))?;
        let plain = without_floats(c, &found);
        let good = solved(&found)
            && has_float(&found)
            && !crate::undefined(&found)
            && size(&plain) <= size(&answer)
            && antiderivative_is_right(c, &without_floats(c, f), x, &plain);
        good.then_some(found)
    });
    let failed = crate::build::take_pending_error().is_some();
    if let Some((Some(found), _)) = found
        && !failed
    {
        return found;
    }
    if !crate::has(&without_floats(c, f), x) {
        // The integral of 1.0**exp(x) is `x`, as SymPy has it.
        return answer;
    }
    c.mul_(vec![float_one(c, f), answer])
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
    let usable_within = |limit: u64, f: &Expr| {
        crate::rule_based::within(limit, || methods(f))
            .unwrap_or(Ok(None))
            .map(|a| a.filter(|a| !crate::undefined(a) || crate::undefined(f)))
    };
    let usable = |f: &Expr| usable_within(crate::rule_based::OTHERS, f);
    let Some(decimals) = exact(c, f, x) else {
        return usable(f);
    };
    let answer = bela_par::work::limited(WORK, || usable(&decimals.exact));
    let used = answer.as_ref().map(|(_, used)| *used);
    let right = |f: &Expr, a: &Expr| {
        !decimals.can_be_checked() || !wrong_everywhere(c, f, x, &without_floats(c, a))
    };
    if let Some((Ok(Some(a)), _)) = answer
        && solved(&a)
        && let Some(a) = decimals.rounded(c, &a)
        && right(&decimals.exact, &a)
    {
        let a = decimals.whole(c, a);
        return Ok(Some(with_its_floats(c, f, x, a, |f| methods(f).ok()?)));
    }
    let _ = crate::build::take_pending_error();
    // Rounded coefficients don't cancel, so polynomials over them grow where the
    // exact ones stay small. What was in vain exactly, or took too long, isn't
    // worth much more with Floats.
    let limit = WORK.max(used.map_or(2 * WORK, |used| as_limit(2 * used)));
    let found = usable_within(limit, f)?.map(|a| plain_conditions(c, &a));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_second_attempt_with_decimals_has_the_work_that_it_needs() {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let x = c.symbol("x");
        let slope = c.number(crate::Number::float(1.5).unwrap());
        let f = c.func_(Func::Exp, vec![c.mul_(vec![slope.clone(), x.clone()])]);
        let expected = c.div_(&f, &slope);
        let exact_first = std::cell::Cell::new(false);
        // A method that only does the decimals, with a good deal of work.
        let method = |f: &Expr| {
            if !has_float(f) {
                exact_first.set(true);
                return Ok(None);
            }
            bela_par::work::charge(3_000_000);
            Ok((!bela_par::work::stop_now()).then(|| expected.clone()))
        };
        let found = antiderivative(&c, &f, &x, method).unwrap();
        assert!(exact_first.get());
        assert_eq!(found, Some(expected.clone()));
    }

    #[test]
    fn the_second_attempt_with_decimals_has_no_allowance_on_the_allowance() {
        crate::test_support::install_subsystems();
        let c = Context::new();
        let x = c.symbol("x");
        let slope = c.number(crate::Number::float(1.5).unwrap());
        let f = c.func_(Func::Exp, vec![c.mul_(vec![slope, x.clone()])]);
        let spent = std::cell::Cell::new(0u64);
        let method = |f: &Expr| {
            if !has_float(f) {
                bela_par::work::charge(50_000_000);
                return Ok(None);
            }
            while !bela_par::work::stop_now() {
                bela_par::work::charge(1_000_000);
                spent.set(spent.get() + 1_000_000);
            }
            Ok(None)
        };
        let found = bela_par::work::with_allowance(30, || antiderivative(&c, &f, &x, method));
        assert_eq!(found.unwrap(), None);
        // The usual 4 million with the allowance, up to 60 million. Twice the
        // work of the exact attempt, taken as a usual limit, would be 100.
        assert!(spent.get() <= 61_000_000, "{}", spent.get());
    }
}
