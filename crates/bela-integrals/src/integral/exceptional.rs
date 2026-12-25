//! Definite integrals at the parameter values where their general form is
//! undefined.
//!
//! The integral of `sqrt(a + x**2)` over `(0, 1)` contains `asinh(sqrt(1/a))`
//! and `log(a)`. It is undefined at `a = 0`, where the integral is `1/2`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::IntegralHints;
use super::doit::{IntegralDoitContext, infinite_part, real_where_finite};
use crate::assume::{Fact, facts};
use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::is_integral;
use crate::traverse::{has, has_node, post_order};

thread_local! {
    pub(crate) static SUSPENDED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Run `f` without the added cases. An integral transform is a function of its
/// variable, and takes its conditions from the first case of the integral.
pub(crate) fn suspended<T>(f: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            SUSPENDED.set(self.0);
        }
    }
    let _restore = Restore(SUSPENDED.replace(true));
    f()
}

/// More single values than this are left alone.
const MOST_VALUES: usize = 3;

fn infinite(e: &Expr) -> bool {
    has_node(e, |n| {
        matches!(
            n.node(),
            Node::Special(Special::Infinity | Special::NegativeInfinity | Special::ComplexInfinity)
        )
    })
}

/// `e` with `p` replaced by `v`: `None` if it has no finite value there.
fn at(c: &Context, e: &Expr, p: &Expr, v: &Expr) -> Option<Expr> {
    let there = c.subs_(e, p, v);
    let failed = crate::build::take_pending_error().is_some();
    there
        .ok()
        .filter(|there| !failed && !crate::undefined(there) && !infinite(there))
}

/// Whether the assumptions on the symbol `p` allow the real number `v`.
fn allowed(p: &Expr, v: &Expr) -> bool {
    let (p, v) = (facts(p), facts(v));
    let agree = |a: Option<bool>, b: Option<bool>| a.is_none() || b.is_none() || a == b;
    agree(p.zero(), v.zero())
        && agree(p.positive(), v.positive())
        && agree(p.negative(), v.negative())
        && agree(p.integer(), v.integer())
        && agree(p.real(), v.real())
        && agree(p.finite(), v.finite())
}

/// The parameter values where a denominator, the argument of a logarithm, or
/// a side of `Ne(p, v)` in `value` vanishes.
fn single_values(c: &Context, value: &Expr, x: &Expr) -> Vec<(Expr, Expr)> {
    let mut found: Vec<(Expr, Expr)> = vec![];
    for n in post_order(std::slice::from_ref(value)) {
        let vanishing = match n.node() {
            Node::Pow([base, power]) if facts(power).negative() == Some(true) => base.clone(),
            Node::Func(Func::Log, a) => a[0].clone(),
            Node::Compound(Compound::Unequality, sides) => c.sub_(&sides[0], &sides[1]),
            _ => continue,
        };
        if has(&vanishing, x) {
            continue;
        }
        for factor in c.make_mul_args(&vanishing) {
            let (base, power) = c.as_base_exp(&factor);
            if facts(&power).positive() != Some(true) {
                continue;
            }
            let symbols: Vec<Expr> = c.free_symbols(&base).into_iter().collect();
            let [p] = &symbols[..] else { continue };
            let Some(parts) = c.linear_coeffs(&base, std::slice::from_ref(p)) else {
                continue;
            };
            let exact = |e: &Expr| e.as_number().is_some_and(|n| n.is_exact());
            if !matches!(p.node(), Node::Symbol(_)) || !parts.iter().all(exact) {
                continue;
            }
            let v = c.neg_(&c.div_(&parts[1], &parts[0]));
            let pair = (p.clone(), v);
            if allowed(p, &pair.1) && !found.contains(&pair) {
                found.push(pair);
            }
        }
    }
    found
}

/// The values of the symbols in the `limits` where the argument of a logarithm
/// with other parameters vanishes: `p = -r` for `log(p + r)`.
fn values_at_the_limits(c: &Context, value: &Expr, x: &Expr, limits: &[Expr]) -> Vec<(Expr, Expr)> {
    let ends: Vec<Expr> = limits.iter().flat_map(|e| c.free_symbols(e)).collect();
    let mut found: Vec<(Expr, Expr)> = vec![];
    for n in post_order(std::slice::from_ref(value)) {
        let Node::Func(Func::Log, a) = n.node() else {
            continue;
        };
        if has(&a[0], x) {
            continue;
        }
        for factor in c.make_mul_args(&a[0]) {
            let base = c.as_base_exp(&factor).0;
            if c.free_symbols(&base).len() < 2 || facts(&base).zero() == Some(false) {
                continue;
            }
            // `p = -r/a` is the same for the upper limit `p`, but isn't
            // defined at `a = 0`: a number as the coefficient is better.
            let solved = |p: &Expr| {
                let parts = c.linear_coeffs(&base, std::slice::from_ref(p))?;
                let exact = parts[0].as_number().is_some_and(|n| n.is_exact());
                let v = c.neg_(&c.div_(&parts[1], &parts[0]));
                (matches!(p.node(), Node::Symbol(_)) && allowed(p, &v)).then_some((exact, v))
            };
            let mut values: Vec<(Expr, bool, Expr)> = ends
                .iter()
                .filter(|p| has(&base, p))
                .filter_map(|p| solved(p).map(|(exact, v)| (p.clone(), exact, v)))
                .collect();
            values.sort_by_key(|(_, exact, _)| !exact);
            if let Some((p, _, v)) = values.into_iter().next()
                && !found.contains(&(p.clone(), v.clone()))
            {
                found.push((p, v));
            }
        }
    }
    found
}

/// Whether `e` is `nan` at `p = v`, as `0*log(0)` is: its terms are infinite
/// there, but `e` can have a limit. Infinite terms with symbols, like
/// `-r*zoo + r*zoo`, don't show that, so the other symbols get numbers.
fn removable(c: &Context, e: &Expr, p: &Expr, v: &Expr) -> bool {
    [1, -1].into_iter().any(|sign| {
        let mut numbers = crate::hash::ExprMap::default();
        let mut number = 5;
        for symbol in c.free_symbols(e).into_iter().filter(|s| s != p) {
            numbers.insert(symbol, c.int(sign * number));
            number = 2 * number + 1;
        }
        let [e, v] = [e, v].map(|e| c.xreplace_one(e, &numbers));
        let there = c.subs_(&e, p, &v);
        let failed = crate::build::take_pending_error().is_some();
        there.is_ok_and(|there| {
            !failed && has_node(&there, |n| matches!(n.node(), Node::Special(Special::NaN)))
        })
    })
}

/// The pieces of `value`, one with the condition `True` if it has none.
fn pieces(c: &Context, value: &Expr) -> Vec<(Expr, Expr)> {
    match value.node() {
        Node::Func(Func::Piecewise, pairs) => pairs
            .iter()
            .map(|p| (p.args()[0].clone(), p.args()[1].clone()))
            .collect(),
        _ => vec![(value.clone(), c.special(Special::True))],
    }
}

/// Whether `cond` only leaves out `p = v`, beside infinite `p`.
fn only_leaves_out(cond: &Expr, p: &Expr, v: &Expr) -> bool {
    let parts = match cond.node() {
        Node::Compound(Compound::And, parts) => &parts[..],
        _ => std::slice::from_ref(cond),
    };
    let mut left_out = false;
    parts.iter().all(|part| match part.node() {
        Node::Compound(Compound::Unequality, s) => {
            let same = s[0] == *p && s[1] == *v;
            left_out |= same;
            same
        }
        Node::Compound(Compound::StrictLessThan | Compound::StrictGreaterThan, s) => {
            s.contains(p) && s.iter().any(|e| facts(e).infinite() == Some(true))
        }
        _ => false,
    }) && left_out
}

/// `e` in a form that is defined at `p = v`, too: a factor that vanishes there
/// cancels in the terms of a sum, or with a common factor of them.
fn without_factor(c: &Context, e: &Expr, x: &Expr, p: &Expr, v: &Expr) -> Result<Option<Expr>> {
    let before = single_values(c, e, x);
    // Another form can be undefined where `e` isn't.
    let better = |form: &Expr| {
        at(c, form, p, v).is_some()
            && single_values(c, form, x)
                .iter()
                .all(|value| before.contains(value))
    };
    let expanded = c.expand(e)?;
    if better(&expanded) {
        return Ok(Some(expanded));
    }
    Ok(Some(c.factor_terms(e, false, false, true)).filter(better))
}

/// Whether a denominator of `f` can get a zero inside `ends` at `p = v`: a
/// pole there can make the integral infinite, which the antiderivative at the
/// ends doesn't show.
fn may_have_pole(
    c: &Context,
    f: &Expr,
    x: &Expr,
    ends: &[Expr],
    (p, v): (&Expr, &Expr),
) -> Result<bool> {
    let negative = |a: &Expr, b: &Expr| facts(&c.sub_(a, b)).extended_negative() == Some(true);
    for n in post_order(std::slice::from_ref(f)) {
        let Node::Pow([base, power]) = n.node() else {
            continue;
        };
        if !has(base, x) || !has(base, p) || facts(power).extended_nonnegative() == Some(true) {
            continue;
        }
        let Some(zeros) = super::poles::real_zeros(c, &c.subs_(base, p, v)?, x)? else {
            return Ok(true);
        };
        for (zero, _) in zeros {
            let outside = ends.contains(&zero)
                || ends.iter().all(|e| negative(e, &zero))
                || ends.iter().all(|e| negative(&zero, e));
            if !outside {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Whether the integrand `there`, for the value `v` of the real parameter `p`,
/// is real between the `ends`.
fn real_at(c: &Context, there: &Expr, ends: &Expr, p: &Expr, v: &Expr) -> Result<bool> {
    let real = |e: &Expr| facts(e).extended_real() == Some(true);
    let line = c.dummy(None, &[(Fact::Real, true)], None)?;
    Ok(real(p)
        && real(v)
        && ends.args()[1..].iter().all(real)
        && real_where_finite(&c.xreplace1(there, &ends.args()[0], &line)))
}

/// `value`, the integral of `f` over `limit`, with a case for each single
/// parameter value where it is undefined and the integral has a finite value.
pub(super) fn complete(
    c: &Context,
    f: &Expr,
    limit: &Expr,
    value: Expr,
    hints: &IntegralHints,
) -> Result<Expr> {
    if SUSPENDED.get() {
        return Ok(value);
    }
    let x = &limit.args()[0];
    let parameters: Vec<Expr> = c
        .free_symbols(f)
        .into_iter()
        .chain(limit.args()[1..].iter().flat_map(|e| c.free_symbols(e)))
        .collect();
    let mut value = value;
    if parameters.iter().all(|p| p == x) || is_integral(&value) {
        return Ok(value);
    }
    let singles = single_values(c, &value, x);
    if singles.len() > MOST_VALUES {
        return Ok(value);
    }
    let mut candidates = values_at_the_limits(c, &value, x, &limit.args()[1..]);
    if candidates.len() > MOST_VALUES {
        candidates.clear();
    }
    candidates.extend(singles);
    if candidates.is_empty() {
        return Ok(value);
    }
    let mut cases = vec![];
    for (p, v) in candidates {
        // A factor that cancels: the value goes on through `p = v`.
        let mut changed = false;
        let mut now = vec![];
        for (e, cond) in pieces(c, &value) {
            if !is_integral(&e) && !infinite(&e) && has(&e, &p) && at(c, &e, &p, &v).is_none() {
                if let Some(cancelled) = without_factor(c, &e, x, &p, &v)? {
                    changed = true;
                    now.push((cancelled, cond));
                    continue;
                }
            }
            now.push((e, cond));
        }
        if changed {
            value = c.piecewise(now, true);
        }
        if at(c, &value, &p, &v).is_some() {
            continue;
        }
        // A parameter of the limits only: an infinite value shows as such.
        let of_the_limits = !has(f, &p) || !c.free_symbols(&v).is_empty();
        // `p*log(p) - p`, for the integral of `log(x)` over `(0, p)`, keeps
        // its usual form.
        if of_the_limits && (v.is_zero() || !removable(c, &value, &p, &v)) {
            continue;
        }
        let there = c.subs_(f, &p, &v)?;
        let ends = c.subs_(limit, &p, &v)?;
        if crate::build::take_pending_error().is_some() || crate::undefined(&there) {
            continue;
        }
        // An answer without cases keeps its form where the integral is infinite.
        let real = !of_the_limits
            && matches!(value.node(), Node::Func(Func::Piecewise, _))
            && real_at(c, &there, &ends, &p, &v)?;
        let pole = may_have_pole(c, f, x, &ends.args()[1..], (&p, &v))?;
        if pole && !real {
            continue;
        }
        let integral = c.limits_new_(Compound::Integral, &there, vec![ends], 1)?;
        let single = if is_integral(&integral) {
            c.integral_doit(&integral, hints)
        } else {
            Ok(integral)
        };
        let failed = crate::build::take_pending_error().is_some();
        let single = single.map(|e| if real { infinite_part(e) } else { e });
        let without_end = |e: &Expr| {
            real && matches!(
                e.node(),
                Node::Special(Special::Infinity | Special::NegativeInfinity)
            )
        };
        let Some(single) = single.ok().filter(|e| {
            !failed
                && (without_end(e)
                    || !pole && !crate::undefined(e) && !infinite(e) && !has_node(e, is_integral))
        }) else {
            continue;
        };
        // What is left after the case `p = v` needs no other piece.
        let mut general = crate::hash::ExprMap::default();
        for n in post_order(std::slice::from_ref(&value)) {
            if matches!(n.node(), Node::Func(Func::Piecewise, _))
                && let [(first, cond), _] = &pieces(c, &n)[..]
                && only_leaves_out(cond, &p, &v)
            {
                general.insert(n.clone(), first.clone());
            }
        }
        if !general.is_empty() {
            value = c.xreplace_one(&value, &general);
        }
        cases.push((single, c.relational(Compound::Equality, &p, &v)?));
    }
    if cases.is_empty() {
        return Ok(value);
    }
    cases.extend(pieces(c, &value));
    Ok(c.piecewise(cases, true))
}
