//! The pack's initial-value and singular-jet rules for separable equations.

use bela_core::assume::facts;
use bela_core::{Compound, Context, Expr, Func, Node, Result};
use bela_ode::ode::OdeOpts;
use bela_ode::ode::deutils::{ode_order, preprocess};
use bela_ode::ode::problem::{OdeProblem, linear_coefficients};
use bela_ode::ode::separable_native::{finite, nonzero, simple_primitive};
use bela_ode::ode::util::*;

/// A zero-data power IVP has distinct regular parameter strata. In the
/// zero-exponent stratum the power is one, not the positive-exponent zero.
pub(super) fn power_zero_ivp(
    c: &Context,
    equation: &Expr,
    function: Option<&Expr>,
    opts: &OdeOpts,
) -> Result<Option<Expr>> {
    let [(condition, value)] = opts.ics.as_slice() else {
        return Ok(None);
    };
    if opts.hint() != "default" || !value.is_zero() {
        return Ok(None);
    }
    let residual = if is_eq(equation) {
        sub(c, &lhs(equation), &rhs(equation))
    } else {
        equation.clone()
    };
    let (r, f) = preprocess(c, &residual, function)?;
    if !is_applied_undef(&f)
        || f.args().len() != 1
        || ode_order(&r, &f) != 1
        || head(condition) != head(&f)
    {
        return Ok(None);
    }
    let x = &f.args()[0];
    let [point] = condition.args() else {
        return Ok(None);
    };
    if !is_symbol(x) || !finite(point) || has(point, x) {
        return Ok(None);
    }
    let powers = atoms_where(
        &r,
        |e| matches!(e.node(), Node::Pow([base, exponent]) if base == &f && is_symbol(exponent) && exponent != x),
    );
    let [power] = powers.as_slice() else {
        return Ok(None);
    };
    let Node::Pow([_, exponent]) = power.node() else {
        unreachable!()
    };
    let dy = diff(c, &f, x)?;
    let a = coeff(c, &r, &dy);
    if !is_rational_lit(&a) || a.is_zero() {
        return Ok(None);
    }
    let lower = sub(c, &r, &m2(c, &a, &dy));
    let q = cancel(c, &div(c, &neg(c, &lower), &m2(c, &a, power)))?;
    if has(&q, &f)
        || has(&q, exponent)
        || !finite(&subs(c, &q, x, point)?)
        || !cancel(
            c,
            &a2(c, &lower, &mul(c, vec![a, q.clone(), power.clone()])),
        )?
        .is_zero()
    {
        return Ok(None);
    }
    let Some(p) = simple_primitive(c, &q, x)? else {
        return Ok(None);
    };
    let p0 = subs(c, &p, x, point)?;
    if !finite(&p0) {
        return Ok(None);
    }
    let positive = c.relational(
        Compound::StrictGreaterThan,
        &f1(c, Func::Re, exponent)?,
        &c.zero(),
    )?;
    let real = eq(c, &f1(c, Func::Im, exponent)?, &c.zero())?;
    let condition = c.and_or(true, vec![positive, real])?;
    let at_zero = eq(c, exponent, &c.zero())?;
    // With no final True arm, unsupported parameter values are undefined.
    let body = c.piecewise(
        vec![(sub(c, &p, &p0), at_zero), (c.zero(), condition)],
        true,
    );
    Ok(Some(eq(c, &f, &body)?))
}

/// An elementary integrating-factor chart with a removable cotangent pole.
/// Use sin/cos form only for the exact reciprocal of tan(x).
pub(super) fn sine_weight_ivp(
    c: &Context,
    equation: &Expr,
    function: Option<&Expr>,
    opts: &OdeOpts,
) -> Result<Option<Expr>> {
    let [(condition, value)] = opts.ics.as_slice() else {
        return Ok(None);
    };
    if opts.hint() != "default" || !has_func(equation, Func::Tan) {
        return Ok(None);
    }
    let r = if is_eq(equation) {
        sub(c, &lhs(equation), &rhs(equation))
    } else {
        equation.clone()
    };
    let (r, f) = preprocess(c, &r, function)?;
    if !is_applied_undef(&f)
        || f.args().len() != 1
        || ode_order(&r, &f) != 1
        || head(condition) != head(&f)
    {
        return Ok(None);
    }
    let x = &f.args()[0];
    let [point] = condition.args() else {
        return Ok(None);
    };
    if !is_symbol(x) || !finite(point) || !finite(value) || has(point, x) || has(value, x) {
        return Ok(None);
    }
    let sin = f1(c, Func::Sin, x)?;
    let cos = f1(c, Func::Cos, x)?;
    let inverse_tan = powi(c, &f1(c, Func::Tan, x)?, -1);
    if !has(&r, &inverse_tan) {
        return Ok(None);
    }
    let regular = xreplace(&r, &[(inverse_tan, div(c, &cos, &sin))])?;
    let Some(linear) = linear_coefficients(c, &regular, &f, 1)? else {
        return Ok(None);
    };
    let [b, a] = linear.terms.as_slice() else {
        return Ok(None);
    };
    if !linear.rhs.is_zero() || !nonzero(&subs(c, a, x, point)?) {
        return Ok(None);
    }
    let weight = m2(c, x, &sin);
    let centre = subs(c, &weight, x, point)?;
    if !nonzero(&centre) || !finite(&subs(c, b, x, point)?) {
        return Ok(None);
    }
    if !cancel(
        c,
        &sub(c, &m2(c, b, &weight), &m2(c, a, &diff(c, &weight, x)?)),
    )?
    .is_zero()
    {
        return Ok(None);
    }
    Ok(Some(eq(c, &f, &div(c, &m2(c, value, &centre), &weight))?))
}

/// At an Euler pole the homogeneous equation has one monomial Frobenius
/// mode. A single stronger pole gives no nonzero Laurent/Puiseux mode.
/// Only an explicitly requested series can use this rule.
pub(super) fn singular_jet(
    c: &Context,
    equation: &Expr,
    function: Option<&Expr>,
    opts: &OdeOpts,
) -> Result<Option<Expr>> {
    if opts.hint() != "1st_power_series" || !opts.ics.is_empty() {
        return Ok(None);
    }
    let n = opts.n.unwrap_or(6);
    if !(3..=12).contains(&n) {
        return Ok(None);
    }
    let residual = if is_eq(equation) {
        sub(c, &lhs(equation), &rhs(equation))
    } else {
        equation.clone()
    };
    let (r, f) = preprocess(c, &residual, function)?;
    if !is_applied_undef(&f) || f.args().len() != 1 || ode_order(&r, &f) != 1 {
        return Ok(None);
    }
    let x = &f.args()[0];
    if !is_symbol(x) || opts.x0.as_ref().is_some_and(|p| !p.is_zero()) {
        return Ok(None);
    }
    let Some(linear) = linear_coefficients(c, &r, &f, 1)? else {
        return Ok(None);
    };
    let [b, a] = linear.terms.as_slice() else {
        return Ok(None);
    };
    if a.is_zero() || b.is_zero() || !linear.rhs.is_zero() {
        return Ok(None);
    }
    let p = cancel(c, &div(c, b, a))?;
    for m in 1..=3 {
        let pole = powi(c, x, -m);
        let scale = cancel(c, &div(c, &p, &pole))?;
        if !is_rational_lit(&scale) || scale.is_zero() {
            continue;
        }
        let tail = c.order(&powi(c, x, n as i64), None)?;
        let body = if m == 1 {
            if facts(&a2(c, &scale, &int(c, n as i64))).positive() != Some(true) {
                return Ok(None);
            }
            let mode = pow(c, x, &neg(c, &scale));
            let check = a2(c, &m2(c, a, &diff(c, &mode, x)?), &m2(c, b, &mode));
            if !cancel(c, &check)?.is_zero() {
                return Ok(None);
            }
            let k = OdeProblem::new(c, &r, &f, x, false).numbered_constants(1);
            a2(c, &m2(c, &k[0], &mode), &tail)
        } else {
            // For a hypothetical first nonzero term x^s, the pole times
            // that term has exponent s-m < s-1, so it cannot cancel.
            tail
        };
        return Ok(Some(eq(c, &f, &body)?));
    }
    Ok(None)
}
