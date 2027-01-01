//! Lambert inversion before a rational base can split into two generators.
use crate::assume::facts;
use crate::error::Result;
use crate::expr::{Context, Expr, Func, Node};
use crate::number::Number;
#[allow(unused_imports)]
use crate::prelude::*;

use super::Sol;

fn rational(e: &Expr) -> bool {
    matches!(
        e.as_number(),
        Some(Number::Integer(_) | Number::Rational(_))
    )
}

/// A*b**(u*x+v) + p*x + q = 0 with exact rational coefficients,
/// b > 0, and A, u and p nonzero. Use the same finite branch convention
/// as the scalar Lambert solver; on the real line these are all the roots.
pub(super) fn solve(c: &Context, f: &Expr, x: &Expr) -> Result<Option<Vec<Sol>>> {
    let Node::Add(terms) = f.node() else {
        return Ok(None);
    };
    for (i, term) in terms.iter().enumerate() {
        let (scale, power) = c.indep_mul(term, x);
        let Node::Pow([base, exponent]) = power.node() else {
            continue;
        };
        if !matches!(base.as_number(), Some(Number::Rational(_)))
            || facts(base).positive() != Some(true)
            || !rational(&scale)
            || scale.is_zero()
        {
            continue;
        }
        let xs = std::slice::from_ref(x);
        let Some(exponent_coeffs) = c.linear_coeffs(exponent, xs) else {
            continue;
        };
        let [u, v] = exponent_coeffs.as_slice() else {
            continue;
        };
        if !rational(u) || !rational(v) || u.is_zero() {
            continue;
        }
        let mut affine = terms.to_vec();
        affine.remove(i);
        let Some(affine_coeffs) = c.linear_coeffs_terms(&affine, x) else {
            continue;
        };
        let [p, q] = affine_coeffs.as_slice() else {
            continue;
        };
        if !rational(p) || !rational(q) || p.is_zero() {
            continue;
        }

        // Let w = -u*ln(b)*(x + q/p), then w*exp(w) = argument.
        let shift = c.neg(&c.div(q, p)?)?;
        let log = c.func(Func::Log, std::slice::from_ref(base))?;
        let rate = c.mul([u.clone(), log])?;
        let intercept = c.add([v.clone(), c.mul([u.clone(), shift.clone()])?])?;
        let amplitude = c.mul([scale, c.pow(base, &intercept)?])?;
        let argument = c.div(&c.mul([rate.clone(), amplitude])?, p)?;
        let turning = c.neg(&c.func(Func::Exp, &[c.int(-1)])?)?;
        let real = facts(x).real() == Some(true);
        let below_turning = c.is_lt(&argument, &turning);
        if below_turning == Some(true) && real {
            return Ok(Some(vec![]));
        }
        let mut branches = vec![0];
        if c.is_lt(&turning, &argument) == Some(true) && facts(&argument).negative() == Some(true) {
            branches.push(-1);
        } else if real && below_turning.is_none() && c.is_lt(&turning, &argument).is_none() {
            return Ok(None);
        }
        let mut roots = Vec::with_capacity(branches.len());
        for branch in branches {
            let w = c.func(Func::LambertW, &[argument.clone(), c.int(branch)])?;
            let root = c.sub(&shift, &c.div(&w, &rate)?)?;
            roots.push(vec![(x.clone(), root)]);
        }
        return Ok(Some(roots));
    }
    Ok(None)
}
