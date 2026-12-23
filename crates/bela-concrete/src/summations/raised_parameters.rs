//! Hypergeometric series with a pair of parameters `s; s + 1`.
//!
//! `s/(s + k) = s*Integral(t**(s + k - 1), (t, 0, 1))`, so termwise integration
//! takes the pair out of the series:
//! `F(s, ...; s + 1, ...; z) = s*Integral(t**(s - 1)*F(...; ...; z*t), (t, 0, 1))`.
use super::*;
#[allow(unused_imports)]
use crate::prelude::*;
#[allow(unused_imports)]
use bela_simplify::prelude::*;

/// How far the value may be from the series, relative to its size.
const CLOSE: f64 = 1e-10;

/// The value of `hyper(ap, bq, z)` at a number `z` that is not zero, by one
/// such integral. The integral must be found, and agree with the series.
pub(super) fn value(
    c: &crate::Context,
    ap: &[Expr],
    bq: &[Expr],
    z: &Expr,
) -> Result<Option<Expr>> {
    let positive = facts(z).positive() == Some(true);
    if !positive && facts(z).negative() != Some(true)
        || !ap.iter().chain(bq).chain([z]).all(crate::assume::is_number)
    {
        return Ok(None);
    }
    let size = if positive { z.clone() } else { c.neg_(z) };
    let mut tried: Vec<&Expr> = vec![];
    for (i, s) in ap.iter().enumerate() {
        let raised = c.add_(vec![s.clone(), c.one()]);
        let Some(j) = bq.iter().position(|b| *b == raised) else {
            continue;
        };
        if facts(s).positive() != Some(true) || tried.contains(&s) {
            continue;
        }
        tried.push(s);
        let without = |list: &[Expr], at: usize| -> Vec<Expr> {
            let mut list = list.to_vec();
            list.remove(at);
            list
        };
        let u = c.dummy(Some("u"), &[(Fact::Positive, true)], None)?;
        let argument = if positive { u.clone() } else { c.neg_(&u) };
        let inner = match c.hyperexpand_hyper(&without(ap, i), &without(bq, j), &argument) {
            Ok(e) => e,
            Err(Error::Unsupported(_)) => continue,
            Err(e) => return Err(e),
        };
        let integrand = c.mul_(vec![c.pow_(&u, &c.sub_(s, &c.one())), inner]);
        let limit = c.tuple_(vec![u.clone(), c.zero(), size.clone()]);
        let Ok(area) = c.integrate_limits(&integrand, &[limit]) else {
            crate::interrupt::check_work()?;
            let _ = crate::build::take_pending_error();
            continue;
        };
        if has(&area, &u) || n_illegal(&area) > 0 {
            continue;
        }
        let value = c.mul_(vec![s.clone(), c.pow_(&size, &c.neg_(s)), area]);
        let number = |e: &Expr| crate::numeric::complex_value_evalf_bounded(c, e, 64);
        let series = super::hypergeometric::unexpanded(c, ap, bq, z);
        if let (Some(v), Some(w)) = (number(&value), number(&series))
            && (v - w).norm() <= CLOSE * w.norm().max(1e-3)
        {
            return Ok(Some(value));
        }
    }
    Ok(None)
}
