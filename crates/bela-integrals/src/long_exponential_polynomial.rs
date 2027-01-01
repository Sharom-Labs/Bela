//! `p(x)*exp(r*x + s)` where every power in the polynomial `p` is so high
//! that `lowergamma` of its order isn't written out as a sum.
//!
//! The sum has a hundred terms or more with alternating signs or a factor
//! near `gamma(k + 1)`, and they cancel near `x = 0`: at `x = 0.2` the sum for
//! `x**100*exp(-x)` has no correct digit in double precision.
//! `lowergamma(k + 1, -r*x)/(-r)**(k + 1)` is the same antiderivative (it is 0
//! at `x = 0`), and entire in `x` and in `r*x`, since its order is a positive
//! integer. `expand_func` gives the sum.

use super::{has, integral::EvalKw};
use crate::assume::facts;
use crate::error::Result;
use crate::expr::{Compound, Expr, Func, Node, Special};
use bela_polytools::prelude::{
    PolyApiContext as _, PolyApiRepresentationContext as _, PolyFactorizationContext as _,
    PolyMoreContext as _,
};

/// The largest degree: numbers to this power are still written out.
const MAX_DEGREE: u32 = 10_000;
/// The largest distance of the degree from the lowest power.
const MAX_SPREAD: i64 = 32;

/// An upper bound of the degree in `x`, or None for anything else than a
/// polynomial of a degree up to `budget`.
fn degree_bound(e: &Expr, x: &Expr, budget: u32, depth: u32) -> Option<u32> {
    let depth = depth.checked_sub(1)?;
    if !has(e, x) {
        return Some(0);
    }
    let degree = match e.node() {
        Node::Symbol(_) if e == x => 1,
        Node::Add(a) => a
            .iter()
            .try_fold(0, |d, e| Some(d.max(degree_bound(e, x, budget, depth)?)))?,
        Node::Mul(a) => a.iter().try_fold(0u32, |d, e| {
            Some(d + degree_bound(e, x, budget.checked_sub(d)?, depth)?)
        })?,
        Node::Pow([base, exp]) => {
            let n = u32::try_from(exp.as_number()?.as_integer()?.to_i64()?).ok()?;
            degree_bound(base, x, budget, depth)?.checked_mul(n)?
        }
        _ => return None,
    };
    (degree <= budget).then_some(degree)
}

pub(super) fn integrate(
    c: &crate::Context,
    f: &Expr,
    x: &Expr,
    kw: &EvalKw,
) -> Result<Option<Expr>> {
    let args = match f.node() {
        Node::Mul(args) => args,
        Node::Add(terms) => {
            let parts = terms.iter().map(|t| integrate(c, t, x, kw));
            let parts: Option<Vec<Expr>> = parts.collect::<Result<_>>()?;
            return Ok(parts.map(|p| c.add_(p)));
        }
        _ => return Ok(None),
    };
    let (mut exponent, mut rest) = (None, vec![]);
    for factor in args.iter() {
        match factor.node() {
            Node::Func(Func::Exp, a) if exponent.is_none() && has(factor, x) => {
                exponent = Some(a[0].clone());
            }
            _ => rest.push(factor.clone()),
        }
    }
    let Some(exponent) = exponent else {
        return Ok(None);
    };
    let p = c.mul_(rest);
    // Most integrands end here, before any polynomial is made.
    if degree_bound(&p, x, MAX_DEGREE, 32).is_none_or(|d| d < 100) || !crate::assume::commutes(f) {
        return Ok(None);
    }
    let Some(linear) = c.linear_coeffs(&exponent, std::slice::from_ref(x)) else {
        return Ok(None);
    };
    let (rate, shift) = (c.neg_(&linear[0]), &linear[1]);
    if has(&rate, x) || has(shift, x) || facts(&rate).zero() == Some(true) {
        return Ok(None);
    }
    let Some(p) = c.as_poly_opt(&p, std::slice::from_ref(x))? else {
        return Ok(None);
    };
    let Some(degree) = c.poly_degree(&p, 0) else {
        return Ok(None);
    };
    let (lowest, _) = c.poly_terms_gcd(&p);
    let Some(lowest) = lowest.first().and_then(|n| i64::try_from(*n).ok()) else {
        return Ok(None);
    };
    if degree - lowest > MAX_SPREAD {
        return Ok(None);
    }
    let z = c.mul_(vec![rate.clone(), x.clone()]);
    let mut terms = vec![];
    for k in lowest..=degree {
        let coefficient = c.poly_nth(&p, &[k as usize]);
        if coefficient.is_zero() {
            continue;
        }
        let order = c.int(k + 1);
        let gamma = c.func_(Func::Lowergamma, vec![order.clone(), z.clone()]);
        if !matches!(gamma.node(), Node::Func(Func::Lowergamma, _)) {
            return Ok(None);
        }
        let scale = c.pow_(&rate, &c.neg_(&order));
        terms.push(c.mul_(vec![coefficient, scale, gamma]));
    }
    let constant = c.exp1(shift);
    let value = c.mul_(vec![constant.clone(), c.add_(terms)]);
    if facts(&rate).zero() == Some(false) || kw.conds != super::Conds::Piecewise {
        return Ok(Some(value));
    }
    let nonzero = c.relational(Compound::Unequality, &rate, &c.zero())?;
    let plain = c.poly_as_expr(&c.poly_integrate(&p, 0, 1)?);
    let plain = c.mul_(vec![constant, plain]);
    Ok(Some(c.piecewise(
        vec![(value, nonzero), (plain, c.special(Special::True))],
        true,
    )))
}
