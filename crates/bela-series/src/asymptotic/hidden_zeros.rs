//! Zeros at the point of a limit or series that aren't written as zeros.
//!
//! `x**2 + x + 1` vanishes at `exp(2*I*pi/3)`, but its value there,
//! `1 + exp(2*I*pi/3) + exp(-2*I*pi/3)`, doesn't look like 0. Taken for a
//! nonzero constant it hides the pole of `1/(x**2 + x + 1)`.
#[allow(unused_imports)]
use crate::prelude::*;

use super::*;

/// A number whose value in a sum can cancel without evaluating to 0.
fn irrational(e: &Expr) -> bool {
    match e.node() {
        Node::Number(_) | Node::Symbol(_) => false,
        Node::Special(s) => matches!(s, Special::Pi),
        Node::Pow(_) | Node::Func(..) | Node::Compound(..) => crate::assume::is_number(e),
        _ => false,
    }
}

/// `e` with `x + x0` for `x`, where the sums that vanish at 0 have no constant
/// term. None if there is none that hides it.
pub(super) fn centered(c: &Context, e: &Expr, x: &Expr, x0: &Expr) -> Result<Option<Expr>> {
    if !crate::assume::is_number(x0)
        || finite(x0) != Some(true)
        || !is_symbol(x)
        || !crate::traverse::any_post_order(&[e.clone(), x0.clone()], irrational)
    {
        return Ok(None);
    }
    let shifted = if x0.is_zero() {
        e.clone()
    } else {
        c.subs1(e, x, &c.add_r(vec![x.clone(), x0.clone()])?)?
    };
    let zero_point = c.zero();
    let mut found = false;
    let g = c.replace_walk(&shifted, false, &mut |n: &Expr| {
        if !is_add(n) || !has(n, x) {
            return Ok(None);
        }
        let at = match c.subs1(n, x, &zero_point) {
            Ok(at) => at,
            // `Min(1/x, 2)` has no value at 0.
            Err(e) if matches!(exc(&e), Exc::Value | Exc::Type | Exc::ZeroDiv) => {
                let _ = crate::build::take_pending_error();
                return Ok(None);
            }
            Err(e) => return Err(e),
        };
        if at.is_zero()
            || at.as_number().is_some()
            || has_illegal(&at)
            || !crate::assume::is_number(&at)
            || !vanishes(c, &at)?
        {
            return Ok(None);
        }
        found = true;
        let mut terms = vec![];
        for t in c.make_add_args(&c.expand_r(n)?) {
            if !has(&t, x) {
                continue;
            }
            let constant = c.subs1(&t, x, &zero_point)?;
            if !constant.is_zero() {
                terms.push(c.neg_(&constant));
            }
            terms.push(t);
        }
        c.add_r(terms).map(Some)
    })?;
    Ok(found.then_some(g))
}

/// Whether the number `at` is 0; an error if it seems to be and nothing proves
/// it.
fn vanishes(c: &Context, at: &Expr) -> Result<bool> {
    if let Some(zero) = c.vanishes(at)? {
        return Ok(zero);
    }
    // `2*cos(1) - exp(I) - exp(-I)`.
    let exponential = c.rewrite_(at, crate::rewrite::Target::Exp)?;
    if c.expand_r(&exponential)?.is_zero() || c.vanishes(&exponential)? == Some(true) {
        return Ok(true);
    }
    // Something without a value stays what it is.
    match c.evalf_complex(at, 53) {
        Some((re, im)) if tiny(&re) && tiny(&im) => {
            Err(not_impl(format!("Not known whether {at} is 0")))
        }
        _ => Ok(false),
    }
}

fn tiny(value: &bela_mp::wide_mpf::Mpf) -> bool {
    value.bc == 0 || value.exp.to_f64() + (value.bc as f64) < -30.0
}
