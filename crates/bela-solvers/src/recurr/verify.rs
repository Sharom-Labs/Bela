//! Check the final formula against the unscaled operator and the user's data.

use super::RecurrContextInternal as _;
use crate::expr::{Func, Node, Special};
use crate::number::Number;
use crate::{Context, Expr, Result};
use std::collections::{BTreeMap, BTreeSet};
use bela_polys::domain::Dom;
use bela_polytools::prelude::{
    PolyApiRepresentationContext as _, PolyFactorizationContext as _, PolyMoreContext as _,
};

fn undefined(e: &Expr) -> bool {
    super::super::util::has_where(e, |x| {
        matches!(
            x.node(),
            Node::Special(
                Special::NaN
                    | Special::ComplexInfinity
                    | Special::Infinity
                    | Special::NegativeInfinity
            )
        )
    })
}

fn inexact(e: &Expr) -> bool {
    super::super::util::has_where(e, |x| x.as_number().is_some_and(|v| !v.is_exact()))
}

fn zero(c: &Context, residual: &Expr) -> Result<bool> {
    let zero = c.zero();
    if *residual == zero {
        return Ok(true);
    }
    if undefined(residual) || inexact(residual) {
        return Ok(false);
    }
    let expanded = c.expand(residual)?;
    Ok(expanded == zero || c.rec_simplify(&expanded)? == zero)
}

/// Exact substitution for sums of geometric sequences. Work in a formal
/// power variable, keeping the constant bases intact: expanding their
/// radicals or trig functions inside a symbolic exponent loses structure.
/// For each base b, the four forward residuals are b^k P(b), k=0..3,
/// where P is the unscaled characteristic polynomial. There is no division
/// by b and no use of power identities across a branch cut.
pub(super) fn geometric(
    c: &Context,
    original: &Expr,
    applications: &[Expr],
    lowest_shift: i64,
    n: &Expr,
    formula: &Expr,
) -> Result<bool> {
    use crate::assume::{Fact, ask, commutes};
    use crate::util::has;
    if undefined(original)
        || inexact(original)
        || formula.is_zero()
        || undefined(formula)
        || inexact(formula)
    {
        return Ok(false);
    }
    let mut bases = Vec::new();
    for term in c.make_add_args(formula) {
        let mut base = None;
        for factor in c.make_mul_args(&term) {
            if !has(&factor, n) {
                if !commutes(&factor) {
                    return Ok(false);
                }
                continue;
            }
            let Node::Pow(args) = factor.node() else {
                return Ok(false);
            };
            if base.is_some() || args[1] != *n || has(&args[0], n) || !commutes(&args[0]) {
                return Ok(false);
            }
            base = Some(args[0].clone());
        }
        let base = base.unwrap_or_else(|| c.one());
        if !bases.contains(&base) {
            bases.push(base);
        }
    }
    let z = c.dummy(None, &[], None)?;
    let mut replacements = Vec::with_capacity(applications.len());
    for term in applications {
        let exponent = c.expand(&c.sub_(&c.sub_(&term.args()[0], n), &c.int(lowest_shift)))?;
        if Context::rec_nonnegative(&exponent).is_none() {
            return Ok(false);
        }
        replacements.push((term.clone(), c.pow_(&z, &exponent)));
    }
    let characteristic = crate::ode_helpers::xreplace(original, &replacements)?;
    if has(&characteristic, n) || !commutes(&characteristic) {
        return Ok(false);
    }
    for base in bases {
        let residual = c.subs(&characteristic, &z, &base)?;
        if !c.rec_simplify(&residual)?.is_zero()
            && !zero(c, &residual)?
            && !(ask(&residual, Fact::Algebraic) == Some(true)
                && crate::ext::polys::polys().minpoly_is_zero(c, &residual) == Some(true))
        {
            return Ok(false);
        }
    }
    Ok(true)
}

fn sample_steps(c: &Context, coeffs: &[Expr], n: &Expr, formula: &Expr) -> Result<BTreeSet<i64>> {
    let mut samples = BTreeSet::from([0, 1, 2, 3]);
    // Cancellation in a symbolic residual can hide a point at which the
    // candidate has a pole. Check every integer pole of a denominator over
    // Q in addition to the forward prefix. Only linear factors over Q can
    // have integer roots.
    for denominator in c.denoms_of(formula, std::slice::from_ref(n)) {
        if !c.rec_is_poly(&denominator, n)? {
            continue;
        }
        let p = c.rec_poly(&denominator, n)?;
        if !matches!(p.dom, Dom::ZZ | Dom::QQ) {
            continue;
        }
        for (factor, _) in c.poly_factor_list(&p)?.1 {
            if c.poly_degree(&factor, 0) != Some(1) {
                continue;
            }
            let root = c.div_(
                &c.neg_(&c.poly_nth(&factor, &[0])),
                &c.poly_nth(&factor, &[1]),
            );
            let Some(index) = Context::rec_nonnegative(&root) else {
                continue;
            };
            for (j, a) in coeffs.iter().enumerate() {
                if !a.is_zero() && index >= j as i64 {
                    samples.insert(index - j as i64);
                }
            }
        }
    }
    Ok(samples)
}

pub(super) fn equation(
    c: &Context,
    original: &Expr,
    applications: &[Expr],
    n: &Expr,
    formula: &Expr,
) -> Result<bool> {
    if inexact(original) {
        return Ok(false);
    }
    let replacements = applications
        .iter()
        .map(|term| Ok((term.clone(), c.subs(formula, n, &term.args()[0])?)))
        .collect::<Result<Vec<_>>>()?;
    let residual = crate::ode_helpers::xreplace(original, &replacements)?;
    if zero(c, &residual)? {
        return Ok(true);
    }
    // A hypergeometric candidate can contain ratios such as
    // Gamma(n+1/2)/Gamma(n-1/2). Expand only gamma calls with a nonintegral
    // rational offset: neither the argument nor any integer shift of it
    // hits a gamma pole on the recurrence's integer lattice.
    let gamma = crate::util::atoms_where(&residual, |e| {
        matches!(e.node(), Node::Func(Func::Gamma, _))
    });
    let mut expanded = Vec::new();
    for call in gamma {
        let offset = c.expand(&c.sub_(&call.args()[0], n))?;
        let Some(Number::Rational(offset)) = offset.as_number() else {
            continue;
        };
        // Expanding a gamma shift builds a finite product. Bound its size.
        if !offset
            .numer()
            .to_i64()
            .is_some_and(|p| p.unsigned_abs() <= 16)
        {
            continue;
        }
        let shift = c.expand_func(&call, false)?;
        if shift != call {
            expanded.push((call, shift));
        }
    }
    if expanded.is_empty() {
        return Ok(false);
    }
    zero(c, &crate::ode_helpers::xreplace(&residual, &expanded)?)
}

pub(super) fn initial(
    c: &Context,
    n: &Expr,
    initial: &[(i64, Expr)],
    formula: &Expr,
) -> Result<bool> {
    if undefined(formula) || inexact(formula) {
        return Ok(false);
    }
    for (index, value) in initial {
        let actual = c.subs(formula, n, &c.int(*index))?;
        if undefined(value)
            || undefined(&actual)
            || inexact(value)
            || !zero(c, &c.sub_(&actual, value))?
        {
            return Ok(false);
        }
    }
    Ok(true)
}

pub(super) fn prefix(
    c: &Context,
    coeffs: &[Expr],
    rhs: &Expr,
    n: &Expr,
    lowest_shift: i64,
    initial: &[(i64, Expr)],
    formula: &Expr,
) -> Result<bool> {
    if inexact(rhs) || coeffs.iter().any(inexact) {
        return Ok(false);
    }
    let mut terms: BTreeMap<_, _> = initial.iter().cloned().collect();
    // Start at the first equation not using a negative term index. Seed
    // unconstrained terms from the formula, then step using the recurrence
    // and the supplied initial values, not the solver's normalized operator.
    // These checks supplement, never replace, the symbolic identity check.
    let order = coeffs.len() - 1;
    for step in sample_steps(c, coeffs, n, formula)? {
        let Some(point) = step.checked_sub(lowest_shift) else {
            return Ok(false);
        };
        let point = c.int(point);
        let mut expected = c.subs(rhs, n, &point)?;
        let at_point = coeffs
            .iter()
            .map(|a| c.subs(a, n, &point))
            .collect::<Result<Vec<_>>>()?;
        if undefined(&expected) || at_point.iter().any(|a| undefined(a)) {
            // The original equation itself is not defined at this index.
            continue;
        }
        for (j, a) in at_point.iter().take(order).enumerate() {
            if coeffs[j].is_zero() {
                continue;
            }
            let Some(index) = step.checked_add(j as i64) else {
                return Ok(false);
            };
            let value = match terms.get(&index) {
                Some(value) => value.clone(),
                None => c.subs(formula, n, &c.int(index))?,
            };
            // A zero weight at one index does not define a missing term.
            if undefined(&value) {
                return Ok(false);
            }
            if !a.is_zero() {
                expected = c.sub_(&expected, &c.mul_(vec![a.clone(), value]));
            }
        }
        let Some(index) = step.checked_add(order as i64) else {
            return Ok(false);
        };
        let actual = c.subs(formula, n, &c.int(index))?;
        if undefined(&actual) {
            return Ok(false);
        }
        let lead = &at_point[order];
        if lead.is_zero() {
            // A singular leading coefficient imposes a constraint instead
            // of determining a new term. Never step by dividing by it.
            if !zero(c, &expected)? {
                return Ok(false);
            }
            continue;
        }
        if !zero(
            c,
            &c.sub_(&c.mul_(vec![lead.clone(), actual.clone()]), &expected),
        )? {
            return Ok(false);
        }
        // A symbolic leading coefficient can still vanish for some values
        // of a parameter. Verify the equation without dividing by it.
        let next = if crate::assume::ask(lead, crate::assume::Fact::Zero) == Some(false) {
            c.div_(&expected, lead)
        } else {
            actual
        };
        terms.insert(index, next);
    }
    Ok(true)
}
