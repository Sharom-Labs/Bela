//! Cheap refusal for a sum of reciprocal exponentials with distinct poles.

use crate::assume::facts;
use crate::error::Result;
use crate::expr::{Context, Expr, Func, Node};
use crate::number::Number;

fn finite_real_literal(e: &Expr) -> bool {
    matches!(
        e.as_number(),
        Some(Number::Integer(_) | Number::Rational(_) | Number::Float(_))
    ) && facts(e).finite() == Some(true)
        && facts(e).real() == Some(true)
}

/// The pole of `a + b/(s*x+t)` with finite real literal coefficients and
/// nonzero b and s. The bounded coefficient check compares the exact stored
/// Float values, never an `nsimplify` rational guess. No auxiliary polynomial
/// or degree based on these numbers is constructed.
fn exponent_pole(c: &Context, arg: &Expr, x: &Expr) -> Result<Option<Expr>> {
    let (shift, dependent) = c.indep_add(arg, x);
    let (residue, inverse) = c.indep_mul(&dependent, x);
    let Node::Pow([base, power]) = inverse.node() else {
        return Ok(None);
    };
    if *power != c.int(-1)
        || !finite_real_literal(&shift)
        || !finite_real_literal(&residue)
        || residue.is_zero()
    {
        return Ok(None);
    }
    let exact_base = c.floats_to_rationals(base)?;
    let Some(parts) = c.linear_coeffs(&exact_base, std::slice::from_ref(x)) else {
        return Ok(None);
    };
    let [slope, intercept] = parts.as_slice() else {
        return Ok(None);
    };
    if !finite_real_literal(slope) || !finite_real_literal(intercept) || slope.is_zero() {
        return Ok(None);
    }
    c.div(&c.neg(intercept)?, slope).map(Some)
}

/// Distinct simple poles prevent affine rational relations between the
/// exponent arguments. There is no common exponential generator for these
/// sums. This is a refusal of the available algorithms, not a theorem that
/// the equation has no roots or that no special case can be solved.
///
/// Keep the guard narrow: in a two-term equality of exponentials the ratio
/// can be inverted even with independent arguments. Mixed signs, powers,
/// logs and products may admit other rewrites; leave them to normal solve.
pub(super) fn independent_reciprocal_exponentials(c: &Context, f: &Expr, x: &Expr) -> Result<bool> {
    if !matches!(f.node(), Node::Add(_))
        || !matches!(x.node(), Node::Symbol(_))
        || crate::order::node_count(f) > 100.0
    {
        return Ok(false);
    }
    let mut todo = vec![f];
    let mut exponentials = Vec::new();
    let mut constant_sign = None;
    let mut term_sign = None;
    while let Some(term) = todo.pop() {
        if let Node::Add(terms) = term.node() {
            todo.extend(terms.iter());
        } else if term.is_zero() {
            continue;
        } else if finite_real_literal(term) {
            if constant_sign.replace(facts(term).positive()).is_some() {
                return Ok(false);
            }
        } else {
            let (coef, fun) = c.indep_mul(term, x);
            let Node::Func(Func::Exp, args) = fun.node() else {
                return Ok(false);
            };
            if !finite_real_literal(&coef) || coef.is_zero() || exponentials.len() == 8 {
                return Ok(false);
            }
            let sign = facts(&coef).positive();
            if sign.is_none() || term_sign.replace(sign).is_some_and(|s| s != sign) {
                return Ok(false);
            }
            exponentials.push(args[0].clone());
        }
    }
    if exponentials.len() < 2
        || !matches!((constant_sign.flatten(), term_sign.flatten()), (Some(a), Some(b)) if a != b)
    {
        return Ok(false);
    }
    let mut first_pole = None;
    let mut distinct = false;
    for arg in exponentials {
        let Some(pole) = exponent_pole(c, &arg, x)? else {
            return Ok(false);
        };
        if let Some(first) = &first_pole {
            distinct |= first != &pole;
        } else {
            first_pole = Some(pole);
        }
    }
    Ok(distinct)
}
