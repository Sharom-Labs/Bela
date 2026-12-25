//! Definite integrals at the parameter values where their general form is
//! undefined.
//!
//! The integral of `sqrt(a + x**2)` over `(0, 1)` contains `asinh(sqrt(1/a))`
//! and `log(a)`. It is undefined at `a = 0`, where the integral is `1/2`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::{IntegralHints, doit::IntegralDoitContext};
use crate::assume::facts;
use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Func, Node, Special};
use crate::is_integral;
use crate::traverse::{has, has_node, post_order};

thread_local! {
    static SUSPENDED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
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

/// The value `v` of the parameter `p`, where the linear `factor` vanishes.
struct Single {
    p: Expr,
    v: Expr,
    factor: Expr,
}

/// `e` with its products multiplied out, but not `factor` itself, so that it
/// cancels in `(factor*u + factor*w)/factor`.
fn without_factor(c: &Context, e: &Expr, factor: &Expr) -> Result<Expr> {
    if matches!(factor.node(), Node::Symbol(_)) {
        return Ok(c.expand_mul_(e));
    }
    let whole = c.dummy(None, &[], None)?;
    let mut map = crate::hash::ExprMap::default();
    map.insert(factor.clone(), whole.clone());
    map.insert(c.neg_(factor), c.neg_(&whole));
    let expanded = c.expand_mul_(&c.xreplace_one(e, &map));
    Ok(c.xreplace1(&expanded, &whole, factor))
}

/// The parameter values where a denominator, the argument of a logarithm, or
/// a side of `Ne(p, v)` in `value` vanishes.
fn single_values(c: &Context, value: &Expr, x: &Expr) -> Vec<Single> {
    let mut found: Vec<Single> = vec![];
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
            let known = found.iter().any(|single| single.p == *p && single.v == v);
            if allowed(p, &v) && !known {
                let p = p.clone();
                found.push(Single { p, v, factor: base });
            }
        }
    }
    found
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
    let candidates = single_values(c, &value, x);
    if candidates.is_empty() || candidates.len() > MOST_VALUES {
        return Ok(value);
    }
    let mut cases = vec![];
    for Single { p, v, factor } in candidates {
        // A factor that cancels: the value goes on through `p = v`.
        let mut changed = false;
        let mut now = vec![];
        for (e, cond) in pieces(c, &value) {
            if !is_integral(&e) && !infinite(&e) && has(&e, &p) && at(c, &e, &p, &v).is_none() {
                let forms = [without_factor(c, &e, &factor)?, c.expand(&e)?];
                if let Some(form) = forms.into_iter().find(|e| at(c, e, &p, &v).is_some()) {
                    changed = true;
                    now.push((form, cond));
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
        let there = c.subs_(f, &p, &v)?;
        let ends = c.subs_(limit, &p, &v)?;
        if crate::build::take_pending_error().is_some() || crate::undefined(&there) {
            continue;
        }
        if may_have_pole(c, f, x, &ends.args()[1..], (&p, &v))? {
            continue;
        }
        let integral = c.limits_new_(Compound::Integral, &there, vec![ends], 1)?;
        let single = if is_integral(&integral) {
            c.integral_doit(&integral, hints)
        } else {
            Ok(integral)
        };
        let failed = crate::build::take_pending_error().is_some();
        let Some(single) = single.ok().filter(|e| {
            !failed && !crate::undefined(e) && !infinite(e) && !has_node(e, is_integral)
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
