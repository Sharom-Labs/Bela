//! Distribute small products of exponential polynomials before heurisch.
//!
//! Products of sums hide the additive structure from the term integrator.
//! Heurisch can instead build a large dense ansatz for these expressions,
//! even when each summand is just a polynomial times an exponential. The
//! rewrite uses distributivity and nonnegative integer powers only; it
//! does not change branches or divide by a parameter.

use super::{dispatch, has, has_integral, integral::EvalKw};
use crate::error::Result;
use crate::expr::{Expr, Func, Node};
#[allow(unused_imports)]
use crate::prelude::*;

const MAX_TERMS: usize = 32;
const MAX_DEPTH: usize = 12;

fn product(c: &crate::Context, left: &[Expr], right: &[Expr]) -> Option<Vec<Expr>> {
    let size = left.len().checked_mul(right.len())?;
    if size > MAX_TERMS {
        return None;
    }
    let mut terms = Vec::with_capacity(size);
    for a in left {
        for b in right {
            terms.push(c.mul_(vec![a.clone(), b.clone()]));
        }
    }
    Some(terms)
}

/// Keep parameter-only coefficients intact. Restrict them to finite scalar
/// arithmetic; interval coefficients, special values and foreign operators
/// must retain their existing evaluation paths.
fn exact_coefficient(f: &Expr, depth: usize, budget: &mut usize) -> bool {
    let Some(left) = budget.checked_sub(1) else {
        return false;
    };
    *budget = left;
    depth <= MAX_DEPTH
        && match f.node() {
            Node::Number(n) => n.is_exact(),
            Node::Symbol(s) => s.subclass().is_none() && !s.is_wild() && !s.is_wild_function(),
            Node::Add(args) | Node::Mul(args) | Node::Func(Func::Exp, args) => {
                args.iter().all(|a| exact_coefficient(a, depth + 1, budget))
            }
            Node::Pow([base, exponent]) => {
                matches!(exponent.as_number(), Some(crate::number::Number::Integer(n))
                    if n.to_i64().is_some_and(|n| (0..=8).contains(&n)))
                    && exact_coefficient(base, depth + 1, budget)
            }
            _ => false,
        }
}

/// Distribute only the part depending on the integration variable.
fn terms(
    c: &crate::Context,
    f: &Expr,
    x: &Expr,
    depth: usize,
    budget: &mut usize,
    saw_exp: &mut bool,
) -> Option<Vec<Expr>> {
    *budget = budget.checked_sub(1)?;
    if depth > MAX_DEPTH {
        return None;
    }
    if f == x {
        return Some(vec![f.clone()]);
    }
    if !has(f, x) {
        return exact_coefficient(f, depth, budget).then(|| vec![f.clone()]);
    }
    match f.node() {
        Node::Add(args) => {
            let mut sum = Vec::new();
            for a in args {
                sum.extend(terms(c, a, x, depth + 1, budget, saw_exp)?);
                if sum.len() > MAX_TERMS {
                    return None;
                }
            }
            Some(sum)
        }
        Node::Mul(args) => {
            let mut out = vec![c.one()];
            for a in args {
                out = product(c, &out, &terms(c, a, x, depth + 1, budget, saw_exp)?)?;
            }
            Some(out)
        }
        Node::Pow([base, power]) => {
            let Some(crate::number::Number::Integer(n)) = power.as_number() else {
                return None;
            };
            let n = n.to_i64()?;
            if !(0..=8).contains(&n) {
                return None;
            }
            let base_terms = terms(c, base, x, depth + 1, budget, saw_exp)?;
            if base_terms.len() == 1 {
                return Some(vec![c.pow_(&base_terms[0], power)]);
            }
            let mut out = vec![c.one()];
            for _ in 0..n {
                out = product(c, &out, &base_terms)?;
            }
            Some(out)
        }
        Node::Func(Func::Exp, args) if args.len() == 1 => {
            // A rational slope cannot introduce a symbolic denominator in
            // the antiderivative of a term. Zero slope needs no special case.
            let coefficients = c.linear_coeffs(&args[0], std::slice::from_ref(x))?;
            if !coefficients[0]
                .as_number()
                .is_some_and(crate::number::Number::is_exact)
                || !exact_coefficient(&coefficients[1], depth + 1, budget)
            {
                return None;
            }
            *saw_exp = true;
            let variable_part = c.mul_(vec![coefficients[0].clone(), x.clone()]);
            Some(vec![c.mul_(vec![
                c.exp1(&coefficients[1]),
                c.exp1(&variable_part),
            ])])
        }
        _ => None,
    }
}

pub(super) fn integrate_distributed(
    c: &crate::Context,
    f: &Expr,
    x: &Expr,
    kw: &EvalKw,
) -> Result<Option<Expr>> {
    // Leave simple binomials and already additive inputs on their existing
    // methods. Target products combining sums that depend on the variable.
    let Node::Mul(args) = f.node() else {
        return Ok(None);
    };
    if args
        .iter()
        .filter(|a| matches!(a.node(), Node::Add(_)) && has(a, x))
        .take(2)
        .count()
        != 2
        || !crate::assume::commutes(f)
    {
        return Ok(None);
    }
    let mut saw_exp = false;
    let Some(parts) = terms(c, f, x, 0, &mut 96, &mut saw_exp) else {
        return Ok(None);
    };
    if !saw_exp {
        return Ok(None);
    }
    let distributed = c.add_(parts);
    if !matches!(distributed.node(), Node::Add(_)) {
        return Ok(None);
    }
    // Do not run heurisch speculatively too. If the ordinary inexpensive
    // methods do not take this sum, the original dispatch still owns it.
    let opts = EvalKw {
        heurisch: Some(false),
        ..*kw
    };
    match dispatch::preserve_unported_hits(|| c.eval_integral(&distributed, x, &opts)) {
        Ok(Some(primitive)) if !has_integral(&primitive) => Ok(Some(primitive)),
        Err(e) if crate::recursion::is_recursion_error(&e) => Err(e),
        _ => Ok(None),
    }
}
