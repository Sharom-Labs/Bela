//! bela correction (not in SymPy 1.14): `log(a**b)` in the integrand.
//!
//! `DifferentialExtension._rewrite_logs` replaces `log(a**b)` (`a` rational
//! in `x`, `b` not an integer) by `b*log(a)`. The two differ by
//! `2*pi*I*k(x)` with `k` integer-valued and locally constant, which is zero
//! only when `b` is real and `a` positive or `-1 < b <= 1`. Otherwise the
//! integrand itself changes (by a step function, whose integral is not
//! constant): SymPy's `integrate(log(x**x), x) = x**2*log(x)/2 - x**2/4` is
//! an antiderivative of `x*log(x)`, not of `log(x**x)`, wrong for real
//! `x < -1` and off the positive real axis (docs/known-differences-index.md, bug 11).
//!
//! The sound replacement is `b*log(a) + C` with `C` a constant: integrate
//! in `x` with `C` held constant, then put back
//! `C = log(a**b) - b*log(a)`. Since that difference is locally constant,
//! the result's derivative is the integrand wherever `k` is continuous:
//! `x*log(x**x) - x**2*log(x)/2 - x**2/4`. When the rewrite is an identity
//! (`b` real and `a` positive or `|b| <= 1`) nothing changes.
//!
//! The tower does the same to any logarithm that is a combination of those
//! before it: with `log(x)` in the tower, `log(x**2)` is `2*log(x)` and
//! `log(-3*x*exp(-x))` is `log(x) - x + log(3) + I*pi`, on one branch only.
//! `DiffExt::held` has the constants for those.
use crate::assume::{Fact, ask};
use crate::error::Result;
use crate::expr::{Context, Expr, Func, Node};
use crate::hash::ExprMap;
use crate::number::Number;
#[allow(unused_imports)]
use crate::prelude::*;

/// The `log(a**b)` atoms of `f` that `_rewrite_logs` would replace by
/// `b*log(a)` although the two are not equal, each with the replacement
/// `b*log(a) + C` (`C` a fresh dummy) and `C`'s value
/// `log(a**b) - b*log(a)`.
pub(super) fn log_power_constants(
    c: &Context,
    f: &Expr,
    x: &Expr,
) -> Result<Vec<(Expr, Expr, Expr, Expr)>> {
    let logs =
        super::extension::rewrite::atoms(f, |e| matches!(e.node(), Node::Func(Func::Log, _)));
    let mut out = vec![];
    for l in logs {
        let Node::Pow([base, exponent]) = l.args()[0].node() else {
            continue;
        };
        if matches!(exponent.as_number(), Some(Number::Integer(_)))
            || !crate::has(&l, x)
            || c.is_expr_kind(
                base,
                std::slice::from_ref(x),
                crate::build_predicates::ExprKind::RationalFunction,
            ) != Some(true)
            || rewrite_is_identity(base, exponent)
        {
            continue;
        }
        let lbase = c.func_(Func::Log, vec![base.clone()]);
        let rewritten = c.mul_(vec![exponent.clone(), lbase]);
        let constant = c.dummy(Some("c"), &[], None)?;
        let value = c.sub_(&l, &rewritten);
        out.push((
            l.clone(),
            c.add_(vec![rewritten, constant.clone()]),
            constant,
            value,
        ));
    }
    Ok(out)
}

/// `log(a**b) == b*log(a)` for every value of the symbols (off the cut of
/// `log`): `b` real and `a` positive, or `b` a real number in `(-1, 1]`.
fn rewrite_is_identity(base: &Expr, exponent: &Expr) -> bool {
    if ask(exponent, Fact::ExtendedReal) != Some(true) {
        return false;
    }
    if ask(base, Fact::ExtendedPositive) == Some(true) {
        return true;
    }
    match exponent.as_number() {
        Some(n @ (Number::Rational(_) | Number::Integer(_))) => {
            n.cmp_value(&Number::Integer(crate::number::Integer::from(-1i64)))
                == std::cmp::Ordering::Greater
                && n.cmp_value(&Number::Integer(crate::number::Integer::from(1i64)))
                    != std::cmp::Ordering::Greater
        }
        _ => false,
    }
}

/// A constant in the tower for the difference between a logarithm and its
/// rewritten form.
#[derive(Clone, Debug)]
pub(crate) struct HeldLog {
    pub(crate) constant: Expr,
    pub(crate) value: Expr,
    /// The value on the branch on which the rewritten form is right.
    pub(crate) usual: Expr,
}

/// Whether `e` has no value where every constant has its usual one.
pub(super) fn singular_on_the_usual_branch(c: &Context, e: &Expr, held: &[HeldLog]) -> bool {
    let usual: crate::hash::ExprMap<Expr> = held
        .iter()
        .map(|h| (h.constant.clone(), h.usual.clone()))
        .collect();
    let there = c.xreplace_one(e, &usual);
    let failed = crate::build::take_pending_error().is_some();
    // `1/(a - log(3) + log(3))` cancels when it is built.
    failed || crate::interval::has_illegal(&there)
}

/// `e` with the constants of [`super::extension::DiffExt::held`] replaced by
/// their values, which may have earlier ones.
pub(super) fn restore_held_logs(c: &Context, e: Expr, held: &[HeldLog]) -> Result<Expr> {
    held.iter().rev().try_fold(
        e,
        |e,
         HeldLog {
             constant, value, ..
         }| {
            let zero = c.zero();
            let held = [(zero.clone(), zero, constant.clone(), value.clone())];
            restore_log_power_constants(c, &e, &held)
        },
    )
}

/// `e` with each held constant replaced by its value; terms holding a
/// constant are distributed so that like terms combine
/// (`C*x -> x*log(x**x) - x**2*log(x)`).
pub(super) fn restore_log_power_constants(
    c: &Context,
    e: &Expr,
    held: &[(Expr, Expr, Expr, Expr)],
) -> Result<Expr> {
    let map: ExprMap<Expr> = held
        .iter()
        .map(|(_, _, k, v)| (k.clone(), v.clone()))
        .collect();
    let terms = c.make_add_args(e);
    let mut out = Vec::with_capacity(terms.len());
    for t in terms {
        if held.iter().any(|(_, _, k, _)| crate::has(&t, k)) {
            let t = crate::subs::xreplace(std::slice::from_ref(&t), &map)?
                .pop()
                .unwrap();
            out.push(c.expand_mul_deep(&c.expand_multinomial(&t)));
        } else {
            out.push(t);
        }
    }
    Ok(c.add_(out))
}
