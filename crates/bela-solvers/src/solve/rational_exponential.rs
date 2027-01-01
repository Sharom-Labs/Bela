//! Lambert inversion before a rational base can split into two generators.
use crate::assume::facts;
use crate::build::evalf::EvalfOptions;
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

/// The value of `e` in double precision, for a real constant.
fn approximate(c: &Context, e: &Expr) -> Option<f64> {
    let value = c.evalf(e, 15, &EvalfOptions::default()).ok()?;
    value.as_number().map(Number::to_f64)
}

/// The root near `approximation` at which the power `b**(u*x+v)` has an
/// integer exponent, when that solves `f = 0` exactly. Lambert W has no
/// closed form for its argument there, such as for `(2/3)**x - x - 1` at 0.
fn exact_root(
    c: &Context,
    f: &Expr,
    x: &Expr,
    approximation: Option<f64>,
    (u, v): (&Expr, &Expr),
) -> Result<Option<Expr>> {
    let (Some(near), Some(slope), Some(start)) =
        (approximation, approximate(c, u), approximate(c, v))
    else {
        return Ok(None);
    };
    let exponent = (slope * near + start).round();
    // Also leaves out NaN.
    if !(exponent.abs() <= 1000.0) {
        return Ok(None);
    }
    let candidate = c.div(&c.sub(&c.int(exponent as i64), v)?, u)?;
    Ok(c.subs(f, x, &candidate)?.is_zero().then_some(candidate))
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
            let near = (|| {
                let w = approximate(c, &w)?;
                Some(approximate(c, &shift)? - w / approximate(c, &rate)?)
            })();
            let root = exact_root(c, f, x, near, (u, v))?.unwrap_or(root);
            roots.push(vec![(x.clone(), root)]);
        }
        return Ok(Some(roots));
    }
    Ok(None)
}
