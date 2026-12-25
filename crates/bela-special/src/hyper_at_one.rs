//! The hypergeometric functions `pFq`, `p = q + 1`, near their branch point
//! `z = 1`, where a Taylor series has infinite coefficients: the connection
//! formulas of Gauss's function in powers of `1 - z` (DLMF 15.8.4, 15.8.10),
//! which are also the expansions of the complete elliptic integrals at `m = 1`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::util::*;
use crate::assume::facts;
use crate::build::asymptotic::Logx;
use crate::build::expr_series_support::pole;
use crate::error::Result;
use crate::expr::{Context, Expr, Func};

/// Whether the series ends, so that the function is a polynomial.
pub(crate) fn terminates(upper: &[Expr]) -> bool {
    upper.iter().any(|a| {
        let known = facts(a);
        known.integer() == Some(true) && known.nonpositive() == Some(true)
    })
}

/// The sum of the lower parameters without that of the upper ones: near 1
/// the function is regular but for a term like `(1 - z)**excess`.
pub(crate) fn excess(c: &Context, upper: &[Expr], lower: &[Expr]) -> Expr {
    c.sub_(&c.add_(lower.to_vec()), &c.add_(upper.to_vec()))
}

/// The expansion of `2F1(a, b; c; 1 - w)` for small `w`, with the terms up to
/// `w**order`. `None` when it isn't known whether `c - a - b` is an integer.
fn gauss(c: &Context, [a, b, d]: [&Expr; 3], w: &Expr, order: i64) -> Option<Expr> {
    let gamma = |e: &Expr| c.sf1(Func::Gamma, e);
    let digamma = |e: &Expr| c.sf2(Func::Polygamma, &c.zero(), e);
    let rising = |e: &Expr, k: i64| c.sf2(Func::RisingFactorial, e, &c.int(k));
    let shifted = |e: &Expr, k: i64| c.a2(e, &c.int(k));
    let s = c.sub_(d, &c.a2(a, b));
    let (da, db) = (c.sub_(d, a), c.sub_(d, b));
    let mut terms = vec![];
    match facts(&s).integer() {
        Some(true) => {
            let m = as_int(&s)?;
            if !(0..=1000).contains(&m) {
                return None;
            }
            let front = c.div_(&gamma(d), &c.m2(&gamma(&da), &gamma(&db)));
            for k in 0..m.min(order + 1) {
                let sign = if k % 2 == 0 { 1 } else { -1 };
                terms.push(c.div_(
                    &c.mul_(vec![
                        c.int(sign),
                        front.clone(),
                        rising(a, k),
                        rising(b, k),
                        c.fact_int(m - k - 1),
                        c.pow_(w, &c.int(k)),
                    ]),
                    &c.fact_int(k),
                ));
            }
            let sign = if m % 2 == 0 { -1 } else { 1 };
            let front = c.div_(&c.m2(&c.int(sign), &gamma(d)), &c.m2(&gamma(a), &gamma(b)));
            let (a, b) = (shifted(a, m), shifted(b, m));
            for k in 0..=(order - m) {
                let constant = c.add_(vec![
                    digamma(&shifted(&a, k)),
                    digamma(&shifted(&b, k)),
                    c.neg_(&digamma(&c.int(k + 1))),
                    c.neg_(&digamma(&c.int(k + m + 1))),
                ]);
                let factor = c.div_(
                    &c.mul_(vec![front.clone(), rising(&a, k), rising(&b, k)]),
                    &c.m2(&c.fact_int(k), &c.fact_int(k + m)),
                );
                let power = c.pow_(w, &c.int(k + m));
                terms.push(c.mul_(vec![factor.clone(), power.clone(), c.log1(w)]));
                terms.push(c.mul_(vec![c.expand_(&c.m2(&factor, &constant)), power]));
            }
        }
        Some(false) => {
            let minus = c.neg_(&s);
            let part = |front: Expr, [p, q, r]: [&Expr; 3], shift: &Expr, last: i64| {
                (0..=last)
                    .map(|k| {
                        c.div_(
                            &c.mul_(vec![
                                front.clone(),
                                rising(p, k),
                                rising(q, k),
                                c.pow_(w, &c.a2(shift, &c.int(k))),
                            ]),
                            &c.m2(&rising(r, k), &c.fact_int(k)),
                        )
                    })
                    .collect::<Vec<_>>()
            };
            let front = c.div_(
                &c.m2(&gamma(d), &gamma(&s)),
                &c.m2(&gamma(&da), &gamma(&db)),
            );
            let one = c.one();
            terms.extend(part(front, [a, b, &c.sub_(&one, &s)], &c.zero(), order));
            let front = c.div_(
                &c.m2(&gamma(d), &gamma(&minus)),
                &c.m2(&gamma(a), &gamma(b)),
            );
            // As many as reach `w**order`.
            let start = as_int(&c.sf1(Func::Floor, &s))?;
            let last = order.checked_sub(start)?;
            if last > 512 {
                return None;
            }
            terms.extend(part(front, [&da, &db, &c.a2(&one, &s)], &s, last));
        }
        None => return None,
    }
    Some(c.add_(terms))
}

/// The series in `x` of `e`, the function of the parameters `upper` and
/// `lower` at `z`, which tends to 1. `None` where the general method is right.
pub(crate) fn nseries(
    c: &Context,
    e: &Expr,
    (upper, lower, z): (&[Expr], &[Expr], &Expr),
    x: &Expr,
    n: &Expr,
    logx: Logx,
) -> Result<Option<Expr>> {
    if upper.len() != lower.len() + 1
        || terminates(upper)
        || upper
            .iter()
            .chain(lower)
            .any(|p| c.free_symbols(p).contains(x))
    {
        return Ok(None);
    }
    let refused = || pole(format!("Cannot expand {e} around 0"));
    let s = excess(c, upper, lower);
    let zero = c.zero();
    if let ([a, b], [d]) = (upper, lower) {
        let w = c.expand_(&c.sub_(&c.one(), z));
        if facts(&s).integer() == Some(true) && facts(&s).negative() == Some(true) {
            // Euler's transformation.
            let rest = c.hyper_(vec![c.sub_(d, a), c.sub_(d, b)], vec![d.clone()], z);
            let product = c.m2(&c.pow_(&w, &s), &rest);
            return c.eval_nseries(&product, x, n, logx, &zero).map(Some);
        }
        let (_, exponent) = c.leadterm(&w, x, None, &zero)?;
        if facts(&exponent).positive() != Some(true) {
            return Err(refused());
        }
        let order = c.to_int(&c.ceiling_(&c.div_(n, &exponent))?)?;
        if order > 512 {
            return Err(refused());
        }
        let sum = gauss(c, [a, b, d], &w, order.max(0)).ok_or_else(refused)?;
        let sum = c.eval_nseries(&sum, x, n, logx, &zero)?;
        let rest = c.order_x(&c.pow_(x, n), x)?;
        return Ok(Some(c.a2(&sum, &rest)));
    }
    // The Taylor series up to the singular term, or a closed form.
    let regular = facts(&c.sub_(&s, n)).positive() == Some(true);
    if regular {
        return Ok(None);
    }
    let t = c.new_dummy(Some("z"), &[]);
    let closed = c.hyperexpand_(&c.hyper_(upper.to_vec(), lower.to_vec(), &t));
    if crate::traverse::has_where(&closed, |n| {
        matches!(
            n.node(),
            crate::expr::Node::Func(Func::Hyper | Func::Meijerg, _)
        )
    }) {
        return Err(refused());
    }
    let closed = c.subs1(&closed, &t, z)?;
    c.eval_nseries(&closed, x, n, logx, &zero).map(Some)
}
