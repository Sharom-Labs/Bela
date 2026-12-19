//! The values of the parameters for which a solution set is no answer.
//!
//! Solving `a*x**2 + x - 1 = 0` or `exp(a*x) = 1` for `x` divides by `a`.
//! The set found holds where `a` is not zero; at `a = 0` the equation is
//! another one and is solved by itself.
#[allow(unused_imports)]
use crate::prelude::*;
use bela_sets::prelude::ConditionContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use crate::Context;
use crate::assume::{Fact, ask};
use crate::error::{Error, Result};
use crate::expr::{Compound, Expr, Func, Node};
use crate::set_node::{is_finiteset, set_kind};
use crate::util::{has, has_where};

/// Add the parameter-only factors of `divisor` that may vanish. We can
/// factor polynomials algebraically, but existing multiplicative factors
/// of a transcendental expression (such as log(b)) also need a guard.
fn add_divisor(
    c: &Context,
    divisor: &Expr,
    parameters: &[Expr],
    out: &mut Vec<Expr>,
) -> Result<()> {
    let free = c.free_symbols(divisor);
    if free.is_empty() || !free.iter().all(|s| parameters.contains(s)) {
        return Ok(());
    }
    let factored = if free.iter().all(|s| c.is_polynomial_in(divisor, s)) {
        c.factor(divisor, &[])?
    } else {
        divisor.clone()
    };
    for factor in c.make_mul_args(&factored) {
        let factor = match factor.node() {
            // A reciprocal cannot vanish on the finite domain where it
            // is defined. Its base belongs to the pole scan instead.
            Node::Pow([_, exponent]) if ask(exponent, Fact::Negative) == Some(true) => continue,
            Node::Pow([base, exponent])
                if ask(exponent, Fact::Integer) == Some(true)
                    && ask(exponent, Fact::Positive) == Some(true) =>
            {
                base.clone()
            }
            _ => factor,
        };
        if factor.as_number().is_none()
            && ask(&factor, Fact::Zero).is_none()
            && !out.contains(&factor)
            && !out.contains(&c.neg_(&factor))
        {
            out.push(factor);
        }
    }
    Ok(())
}

/// What `e` divides by, and what its conditions require not to be zero.
fn divisors(c: &Context, e: &Expr, parameters: &[Expr]) -> Result<Vec<Expr>> {
    let mut out = vec![];
    for part in crate::traverse::post_order(std::slice::from_ref(e)) {
        match part.node() {
            Node::Pow([base, exponent]) if ask(exponent, Fact::Negative) == Some(true) => {
                add_divisor(c, base, parameters, &mut out)?;
            }
            Node::Compound(Compound::Unequality, sides)
                if sides.iter().all(crate::build::logic::is_expr) =>
            {
                add_divisor(c, &c.sub(&sides[0], &sides[1])?, parameters, &mut out)?;
            }
            _ => {}
        }
    }
    Ok(out)
}

/// What multiplies `x` inside the functions and exponents of `e`. Inverting
/// divides by it, which the answer need not show: `exp(a*x) = 1` has the one
/// real root `log(1)/a = 0`, and every `x` is a root at `a = 0`.
fn inner_coefficients(c: &Context, e: &Expr, x: &Expr, parameters: &[Expr]) -> Result<Vec<Expr>> {
    let mut out = vec![];
    for part in crate::traverse::post_order(std::slice::from_ref(e)) {
        let argument = match part.node() {
            Node::Pow([_, exponent]) => exponent,
            Node::Func(_, args) if args.len() == 1 => &args[0],
            _ => continue,
        };
        if has(argument, x) {
            let (_, dependent) = c.indep_add(argument, x);
            add_divisor(c, &c.indep_mul(&dependent, x).0, parameters, &mut out)?;
        }
    }
    Ok(out)
}

/// The factors that the condition of `answer` already requires not to be 0.
fn required(c: &Context, answer: &Expr, parameters: &[Expr]) -> Result<Vec<Expr>> {
    let mut out = vec![];
    if let (Some(Compound::ConditionSet), [_, condition, _]) = (set_kind(answer), answer.args()) {
        let conditions = match condition.node() {
            Node::Compound(Compound::And, parts) => parts.to_vec(),
            _ => vec![condition.clone()],
        };
        for part in &conditions {
            if let Node::Compound(Compound::Unequality, sides) = part.node()
                && sides.iter().all(crate::build::logic::is_expr)
            {
                add_divisor(c, &c.sub(&sides[0], &sides[1])?, parameters, &mut out)?;
            }
        }
    }
    Ok(out)
}

/// The solutions of `f = 0`, an equation that has `x`, for all parameters.
fn solutions(c: &Context, f: &Expr, x: &Expr, domain: &Expr) -> Result<Expr> {
    let answer = match c.solveset_coefficient_fibers(f, x, domain)? {
        Some(answer) => answer,
        None => c.solveset_full(f, Some(x), domain)?,
    };
    complete_for_parameters(c, f, x, domain, answer)
}

/// `set` where `condition`, which does not involve `x`, holds.
fn under_condition(c: &Context, x: &Expr, condition: &Expr, set: &Expr) -> Result<Expr> {
    match (set_kind(set), set.args()) {
        (Some(Compound::EmptySet), _) => Ok(set.clone()),
        (Some(Compound::Union), parts) => {
            let parts = parts
                .iter()
                .map(|part| under_condition(c, x, condition, part))
                .collect::<Result<Vec<_>>>()?;
            c.set_union(parts, true)
        }
        (Some(Compound::ConditionSet), [variable, inner, base]) if !has(condition, variable) => {
            let both = c.and_or(true, vec![condition.clone(), inner.clone()])?;
            c.condition_set(variable, &both, base)
        }
        _ => c.condition_set(x, condition, set),
    }
}

/// A parameter and the value at which `divisor` is zero.
fn zero_of(c: &Context, divisor: &Expr, parameters: &[Expr]) -> Result<Option<(Expr, Expr)>> {
    let log_arg = |e: &Expr| match e.node() {
        Node::Func(Func::Log, args) if args.len() == 1 => Some(args[0].clone()),
        _ => None,
    };
    let affine = match divisor.node() {
        // A finite principal log is zero exactly at 1, and two finite
        // principal logs agree exactly when their arguments agree.
        Node::Func(Func::Log, args) if args.len() == 1 => c.sub(&args[0], &c.one())?,
        Node::Add(terms) if terms.len() == 2 => {
            if let Some((a, b)) = log_arg(&terms[0])
                .zip(log_arg(&c.neg_(&terms[1])))
                .or_else(|| log_arg(&terms[1]).zip(log_arg(&c.neg_(&terms[0]))))
            {
                c.sub(&a, &b)?
            } else {
                divisor.clone()
            }
        }
        _ => divisor.clone(),
    };
    for p in parameters {
        if let Some(parts) = c.linear_coeffs(&affine, std::slice::from_ref(p))
            && parts[0].as_number().is_some()
            && !parts[0].is_zero()
        {
            return Ok(Some((p.clone(), c.div(&c.neg(&parts[1])?, &parts[0])?)));
        }
    }
    Ok(None)
}

/// Exclude known original poles even when specialization cancels their
/// enclosing term, as in `b*exp(a/x)` at `b=0`. We can certify the roots
/// of parameter-free affine denominators without another solver call.
fn fiber_domain(c: &Context, f: &Expr, x: &Expr, domain: &Expr) -> Result<Option<Expr>> {
    let mut poles = Vec::new();
    for e in crate::traverse::post_order(std::slice::from_ref(f)) {
        if let Node::Pow([base, exponent]) = e.node()
            && ask(exponent, Fact::Negative) == Some(true)
            && has(base, x)
        {
            let Some(affine) = c.linear_coeffs(base, std::slice::from_ref(x)) else {
                return Ok(None);
            };
            if affine.iter().any(|a| !c.free_symbols(a).is_empty())
                || ask(&affine[0], Fact::Zero) != Some(false)
            {
                return Ok(None);
            }
            poles.push(c.div(&c.neg(&affine[1])?, &affine[0])?);
        }
    }
    if poles.is_empty() {
        return Ok(Some(domain.clone()));
    }
    let poles = c.finite_set(poles, true)?;
    c.set_complement(domain, &poles, true).map(Some)
}

/// `answer`, a solution set of `f = 0` for `x`, completed for the values of
/// the parameters at which it divides by zero.
pub(super) fn complete_for_parameters(
    c: &Context,
    f: &Expr,
    x: &Expr,
    domain: &Expr,
    answer: Expr,
) -> Result<Expr> {
    let difference = match f.node() {
        Node::Compound(Compound::Equality, sides) => c.sub(&sides[0], &sides[1])?,
        _ if crate::build::logic::is_expr(f) => f.clone(),
        _ => return Ok(answer),
    };
    let mut parameters: Vec<Expr> = c
        .free_symbols(&difference)
        .into_iter()
        .filter(|s| s != x && ask(s, Fact::Commutative) == Some(true))
        .collect();
    if parameters.is_empty() || set_kind(&answer) == Some(Compound::EmptySet) {
        return Ok(answer);
    }
    crate::order::ordered(&mut parameters);
    // Where `f` has a pole itself there is nothing to solve.
    let mut poles = divisors(c, &difference, &parameters)?;
    // The base of `a**x` is not divided by: the solvers require `a != 0`
    // because they write the power as an exponential.
    for part in crate::traverse::post_order(std::slice::from_ref(&difference)) {
        if let Node::Pow([base, exponent]) = part.node()
            && has(exponent, x)
        {
            add_divisor(c, base, &parameters, &mut poles)?;
        }
    }
    let mut zeros = divisors(c, &answer, &parameters)?;
    zeros.retain(|d| !poles.contains(d) && !poles.contains(&c.neg_(d)));
    let mut hidden = inner_coefficients(c, &difference, x, &parameters)?;
    hidden.retain(|d| {
        [&poles, &zeros]
            .iter()
            .all(|known| !known.contains(d) && !known.contains(&c.neg_(d)))
    });
    if zeros.is_empty() && hidden.is_empty() {
        return Ok(answer);
    }
    let zero = c.zero();
    let equation = |e: &Expr| c.relational(Compound::Equality, e, &zero);
    if let (Some(Compound::ConditionSet), [variable, condition, base]) =
        (set_kind(&answer), answer.args())
        && base == domain
        && has(condition, variable)
    {
        if zeros.is_empty() {
            return Ok(answer);
        }
        // Nothing was solved: the equation itself says it all.
        return c.condition_set(x, &equation(&difference)?, domain);
    }
    let known = required(c, &answer, &parameters)?;
    let nonpolynomial = zeros
        .iter()
        .chain(&hidden)
        .any(|factor| parameters.iter().any(|p| !c.is_polynomial_in(factor, p)));
    // Apply the extra precaution on the newly enabled fibers. Existing
    // polynomial specializations have their own domain handling.
    let valid_domain = if nonpolynomial {
        fiber_domain(c, &difference, x, domain)?
    } else {
        Some(domain.clone())
    };
    let mut cases: Vec<(Expr, Expr)> = vec![];
    let mut regular = vec![];
    for divisor in zeros.iter().chain(&hidden) {
        let base_domain = valid_domain.as_ref().unwrap_or(domain);
        let (f, domain) = match zero_of(c, divisor, &parameters)? {
            Some((parameter, value)) => (
                c.subs(&difference, &parameter, &value)?,
                c.subs(base_domain, &parameter, &value)?,
            ),
            None => (c.subs(&difference, divisor, &zero)?, base_domain.clone()),
        };
        if hidden.contains(divisor) && has(&f, x) {
            // Nothing was divided by the coefficient after all.
            continue;
        }
        let undefined = has_where(&f, |e| {
            super::is_infinite_special(e)
                || matches!(e.node(), Node::Special(crate::expr::Special::NaN))
        });
        let at_zero = if undefined {
            c.empty_set()
        } else if valid_domain.is_none() {
            c.condition_set(x, &equation(&difference)?, &domain)?
        } else if !has(&f, x) || f == difference {
            c.condition_set(x, &equation(&f)?, &domain)?
        } else {
            match solutions(c, &f, x, &domain) {
                Err(Error::NotImplemented(_)) => c.condition_set(x, &equation(&f)?, &domain)?,
                solutions => solutions?,
            }
        };
        if !known.contains(divisor) && !known.contains(&c.neg_(divisor)) {
            regular.push(c.relational(Compound::Unequality, divisor, &zero)?);
        }
        let condition = equation(divisor)?;
        if nonpolynomial
            && let Some((old_condition, _)) = cases.iter_mut().find(|(_, set)| *set == at_zero)
        {
            *old_condition = c.and_or(false, vec![old_condition.clone(), condition])?;
        } else {
            cases.push((condition, at_zero));
        }
    }
    if cases.is_empty() {
        return Ok(answer);
    }
    // A root such as 0 of `a*x**2 + x` that every case has needs no condition.
    let mut always = unconditional_roots(c, &answer);
    always.retain(|root| {
        cases
            .iter()
            .all(|(_, set)| unconditional_roots(c, set).contains(root))
    });
    let always = c.finite_set(always, true)?;
    cases.push((c.and_or(true, regular)?, answer));
    let mut parts = vec![always.clone()];
    for (condition, set) in &cases {
        let rest = without_roots(c, set, &always)?;
        parts.push(under_condition(c, x, condition, &rest)?);
    }
    c.set_union(parts, true)
}

/// The members of `set` listed without a condition.
fn unconditional_roots(c: &Context, set: &Expr) -> Vec<Expr> {
    match set_kind(set) {
        Some(Compound::Union) => set
            .args()
            .iter()
            .flat_map(|part| unconditional_roots(c, part))
            .collect(),
        _ if is_finiteset(set) => c.elements(set).to_vec(),
        _ => vec![],
    }
}

/// `set` with the listed members `roots` left out.
fn without_roots(c: &Context, set: &Expr, roots: &Expr) -> Result<Expr> {
    match set_kind(set) {
        Some(Compound::Union) => {
            let parts = set
                .args()
                .iter()
                .map(|part| without_roots(c, part, roots))
                .collect::<Result<Vec<_>>>()?;
            c.set_union(parts, true)
        }
        _ if is_finiteset(set) => {
            let mut members = c.elements(set).to_vec();
            members.retain(|m| !unconditional_roots(c, roots).contains(m));
            c.finite_set(members, true)
        }
        _ => Ok(set.clone()),
    }
}
