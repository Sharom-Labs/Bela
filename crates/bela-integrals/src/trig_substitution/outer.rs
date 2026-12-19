//! A small, branch-preserving solver for the transformed differential.
//! Unsupported outer integrals decline without starting a speculative search.
use super::*;

/// Integrate in the new coordinate before composing back. The exact
/// polynomial kernel and the elementary rules here do not start another
/// speculative Risch/heurisch search on a failed candidate.
pub(super) fn integrate(
    c: &Context,
    e: &Expr,
    u: &Expr,
    chart: &Chart<'_>,
) -> Result<Option<Expr>> {
    let p = |e: &Expr| {
        chart
            .polynomial(e)
            .and_then(|(a, b)| b.is_zero().then_some(a))
    };
    if !crate::has(e, u) {
        return Ok(Some(e * u));
    }
    if let Some(poly) = p(e) {
        return expr(c, &primitive_poly(&poly), u).map(Some);
    }
    match e.node() {
        Node::Add(items) => {
            let mut result = Vec::new();
            for item in items {
                let Some(a) = integrate(c, item, u, chart)? else {
                    return Ok(None);
                };
                result.push(a);
            }
            c.add(result).map(Some)
        }
        Node::Mul(items) => {
            let mut constant = Vec::new();
            let mut weight = SPoly::one(&chart.ring);
            let mut head = None;
            for item in items {
                if let Some(poly) = p(item) {
                    if weight.degree(0) + poly.degree(0) > DEGREE as i64 {
                        return Ok(None);
                    }
                    weight = weight.mul(&poly);
                } else if !crate::has(item, u) {
                    constant.push(item.clone());
                } else if head.replace(item).is_some() {
                    return Ok(None);
                }
            }
            let result = match head {
                None => expr(c, &primitive_poly(&weight), u)?,
                Some(head) if weight.is_ground() => {
                    let Some(result) = integrate(c, head, u, chart)? else {
                        return Ok(None);
                    };
                    expr(c, &weight, u)? * result
                }
                Some(head) => {
                    let result = if let Node::Pow([base, power]) = head.node() {
                        affine_power(c, base, power, &weight, u, chart)?
                    } else {
                        affine_function(c, head, &weight, u, chart)?
                    };
                    let Some(result) = result else {
                        return Ok(None);
                    };
                    result
                }
            };
            Ok(Some(c.mul(constant)? * result))
        }
        Node::Func(Func::Exp | Func::Sin | Func::Cos, _) => {
            affine_function(c, e, &SPoly::one(&chart.ring), u, chart)
        }
        Node::Pow([base, power]) => {
            let Some(q) = p(base) else { return Ok(None) };
            if !matches!(
                power.as_number(),
                Some(Number::Integer(_) | Number::Rational(_))
            ) {
                return Ok(None);
            }
            if q.degree(0) == 1 {
                let slope = expr(c, &q.diff_in(0), u)?;
                let n = power + c.one();
                return Ok(Some(if n.is_zero() {
                    base.log() / slope
                } else {
                    base.pow(&n) / (slope * n)
                }));
            }
            if q.degree(0) == 2 && (*power == -c.half() || *power == c.int(-1)) {
                let k = q.k();
                let (_, lc) = q.leading_term().expect("quadratic");
                let h = k.exquo(&q.diff_in(0).constant(), &k.mul(&k.from_int(-2), lc));
                let Ok(h) = h else { return Ok(None) };
                let d = to_sympy(c, lc);
                let a = to_sympy(c, &q.evaluate_univariate(&h));
                use bela_core::assume::{Fact, ask};
                if ask(&a, Fact::Positive) != Some(true) {
                    return Ok(None);
                }
                // q = a ± |d|(u-h)^2 with a positive. Positive scales
                // preserve principal roots; don't denest a negative scale.
                let convex = ask(&d, Fact::Positive) == Some(true);
                let d = if convex { d } else { -d };
                let v = (u - to_sympy(c, &h)) * (&d / &a).pow(&c.half());
                if *power == -c.half() {
                    let head = if convex { Func::Asinh } else { Func::Asin };
                    return Ok(Some(c.func(head, &[v])? / d.pow(&c.half())));
                }
                if convex {
                    return Ok(Some(c.func(Func::Atan, &[v])? / (a * d).pow(&c.half())));
                }
            }
            Ok(None)
        }
        _ => Ok(None),
    }
}

/// For an affine base v = a*u + b, express the polynomial weight in v
/// and integrate each exact power. Keep v intact: expanding or splitting
/// the original nonintegral power would change its principal branch.
fn affine_power(
    c: &Context,
    base: &Expr,
    power: &Expr,
    weight: &SPoly,
    u: &Expr,
    chart: &Chart<'_>,
) -> Result<Option<Expr>> {
    if !matches!(
        power.as_number(),
        Some(Number::Integer(_) | Number::Rational(_))
    ) {
        return Ok(None);
    }
    let Some((q, b)) = chart.polynomial(base) else {
        return Ok(None);
    };
    if !b.is_zero() || q.degree(0) != 1 {
        return Ok(None);
    }
    let slope = expr(c, &q.diff_in(0), u)?;
    let Some(weight) = compose_inverse(weight, &q) else {
        return Ok(None);
    };
    let terms = weight.ordered_terms().into_iter().map(|(m, coefficient)| {
        let n = power + c.int(m[0] as i64 + 1);
        let scale = to_sympy(c, &coefficient) / &slope;
        if n.is_zero() {
            scale * base.log()
        } else {
            scale * base.pow(&n) / n
        }
    });
    c.add(terms.collect::<Vec<_>>()).map(Some)
}

// Repeated integration by parts terminates after deg(weight) + 1
// steps. For the trigonometric pair rotate the primitive at each step;
// for exp the head stays fixed. Only a rational nonzero slope is admitted.
fn affine_function(
    c: &Context,
    head: &Expr,
    weight: &SPoly,
    u: &Expr,
    chart: &Chart<'_>,
) -> Result<Option<Expr>> {
    let Node::Func(fun @ (Func::Exp | Func::Sin | Func::Cos), args) = head.node() else {
        return Ok(None);
    };
    let [v] = args.as_ref() else { return Ok(None) };
    let Some((a, b)) = chart.polynomial(v) else {
        return Ok(None);
    };
    if !b.is_zero() || a.degree(0) != 1 {
        return Ok(None);
    }
    let k = a.k();
    let slope = a.diff_in(0).constant();
    let Ok(divisor) = k.exquo(&k.from_int(-1), &slope) else {
        return Ok(None);
    };
    let mut fun = *fun;
    let mut weight = weight.clone();
    let mut terms = Vec::new();
    while !weight.is_zero() {
        let (next, scale) = match fun {
            Func::Exp => (fun, slope.clone()),
            Func::Sin => (Func::Cos, k.neg(&slope)),
            _ => (Func::Sin, slope.clone()),
        };
        let coefficient = expr(c, &weight, u)? / to_sympy(c, &scale);
        terms.push(coefficient * c.func(next, args)?);
        weight = weight.diff_in(0).mul_ground(&divisor);
        fun = next;
        // A sign from integrating sin is part of the new cyclic head.
        if scale != slope {
            weight = weight.neg();
        }
    }
    c.add(terms).map(Some)
}
