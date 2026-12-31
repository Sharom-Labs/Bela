//! Rounded exponents need not retain exact integer offsets. For two power
//! products on a provably monotone chart, solve their actual log ratio, not
//! a polynomial obtained by rounding the exponent differences.

use num_rational::BigRational as Q;
use num_traits::{Signed, ToPrimitive, Zero};

use crate::build::evalf::EvalfOptions;
use crate::error::Result;
use crate::expr::{Context, Expr, Func};
use crate::number::Integer;

fn rat(c: &Context, q: &Q) -> Expr {
    c.rat(
        Integer::from_big(q.numer().clone()),
        Integer::from_big(q.denom().clone()),
    )
}

pub(super) fn roots(
    c: &Context,
    x: &Expr,
    bases: &[Expr],
    exponents: &[Vec<Q>],
    residual: &[Vec<Expr>],
) -> Result<Option<Vec<Expr>>> {
    let ([left, right], [a, b]) = (exponents, residual) else {
        return Ok(None);
    };
    let coefficient = |term: &[Expr]| {
        c.mul_(term.to_vec())
            .as_number()
            .and_then(|n| n.exact_value())
    };
    let (Some(a), Some(b)) = (coefficient(a), coefficient(b)) else {
        return Ok(None);
    };
    if a.is_zero() || b.is_zero() || a.is_positive() == b.is_positive() {
        return Ok(None);
    }
    let mut factors = vec![];
    let (mut lower, mut upper): (Option<Q>, Option<Q>) = (None, None);
    let (mut increasing, mut positive_slope_weight, mut negative_slope_weight) =
        (None, Q::zero(), Q::zero());
    for (base, (p, q)) in bases.iter().zip(left.iter().zip(right)) {
        // Every boundary point is a pole of at least one term in the input,
        // so our open interval does not omit a point where it is defined.
        if !p.is_negative() && !q.is_negative() {
            return Ok(None);
        }
        let Some(parts) = c.linear_coeffs(base, std::slice::from_ref(x)) else {
            return Ok(None);
        };
        let [slope, intercept] = parts.as_slice() else {
            return Ok(None);
        };
        let (Some(slope), Some(intercept)) = (slope.as_number(), intercept.as_number()) else {
            return Ok(None);
        };
        let (Some(m), Some(b)) = (slope.exact_value(), intercept.exact_value()) else {
            return Ok(None);
        };
        let delta = p - q;
        if m.is_zero() || delta.is_zero() {
            return Ok(None);
        }
        let sign = m.is_positive() == delta.is_positive();
        if increasing.replace(sign).is_some_and(|prior| prior != sign) {
            return Ok(None);
        }
        let endpoint = -&b / &m;
        if m.is_positive() {
            lower = Some(lower.map_or_else(|| endpoint.clone(), |old| old.max(endpoint.clone())));
            positive_slope_weight += delta.abs();
        } else {
            upper = Some(upper.map_or_else(|| endpoint.clone(), |old| old.min(endpoint.clone())));
            negative_slope_weight += delta.abs();
        }
        factors.push((m, b, delta));
    }
    let (Some(mut lo), Some(mut hi), Some(increasing)) = (lower, upper, increasing) else {
        return Ok(None);
    };
    let two = Q::from_integer(2.into());
    if lo >= hi || positive_slope_weight >= two || negative_slope_weight >= two {
        return Ok(None);
    }
    // On the positive interval every contribution delta*m/u to the log
    // derivative has the same sign; the log ratio tends to opposite infinities
    // at the two limits. Outside it, the negative bases all have the same
    // slope sign, so the ratio has a nonzero phase of magnitude < 2*pi.
    // Off the real axis all weighted phases have the same sign. The largest
    // arguments from opposite slope groups subtend less than pi in total:
    // (z-lo)/(hi-z) preserves the half-plane. With each group's weight < 2,
    // their weighted sum cannot wrap to zero either.
    let opts = EvalfOptions::default();
    let log_coefficient = c.func_(Func::Log, vec![rat(c, &(-a / b))]);
    let log_ratio = |point: &Q| -> Result<Option<f64>> {
        let mut terms = vec![log_coefficient.clone()];
        for (m, b, delta) in &factors {
            let value = m * point + b;
            if !value.is_positive() {
                return Ok(None);
            }
            terms.push(c.mul_(vec![
                rat(c, delta),
                c.func_(Func::Log, vec![rat(c, &value)]),
            ]));
        }
        let Ok(value) = c.evalf(&c.add_(terms), 42, &opts) else {
            return Ok(None);
        };
        Ok(value
            .as_number()
            .map(|n| n.to_f64())
            .filter(|v| v.is_finite()))
    };
    for _ in 0..68 {
        let mid = (&lo + &hi) / &two;
        let Some(value) = log_ratio(&mid)? else {
            return Ok(None);
        };
        if (value < 0.0) == increasing {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let mid = (&lo + &hi) / &two;
    let Some(root) = mid.to_f64().filter(|x| x.is_finite()) else {
        return Ok(None);
    };
    let answer = c.float(root);
    let Some(n) = answer.as_number() else {
        return Ok(None);
    };
    let Some(value) = n.exact_value() else {
        return Ok(None);
    };
    if !log_ratio(&value)?.is_some_and(|v| v.abs() < 1e-13) {
        return Ok(None);
    }
    Ok(Some(vec![answer]))
}
