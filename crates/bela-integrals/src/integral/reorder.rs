//! A multiple integral in another order.
//!
//! The inner integral of `Heaviside(x - y**2)` over `y` has no value without
//! knowing `x`, but the one over `x` has. The orders have the same value where
//! the absolute value of the integrand has a finite integral (Fubini), and
//! where the integrand has one sign (Tonelli). Without that they can differ:
//! `(x**2 - y**2)/(x**2 + y**2)**2` over the unit square.

#[allow(unused_imports)]
use crate::prelude::*;

use std::cell::Cell;

use super::IntegralHints;
use crate::assume::facts;
use crate::error::Result;
use crate::expr::{Compound, Context, Expr, Func, Node};
use crate::is_integral;
use crate::traverse::post_order;

/// The work for all other orders together.
const WORK: u64 = 5_000_000;

thread_local! {
    /// Whether the integral is already one in another order.
    pub(crate) static ACTIVE: Cell<bool> = const { Cell::new(false) };
}

struct Active(bool);

impl Drop for Active {
    fn drop(&mut self) {
        ACTIVE.set(self.0);
    }
}

/// `Integral(f, *limits)` with another variable innermost, where the order
/// makes no difference and that one can be done.
pub(super) fn integrate(
    c: &Context,
    f: &Expr,
    limits: &[Expr],
    hints: &IntegralHints,
) -> Result<Option<Expr>> {
    let variables: Vec<Expr> = limits.iter().map(|l| l.args()[0].clone()).collect();
    if limits.len() < 2
        || ACTIVE.get()
        || limits.iter().any(|l| l.args().len() != 3)
        || variables
            .iter()
            .enumerate()
            .any(|(i, v)| variables[..i].contains(v))
    {
        return Ok(None);
    }
    let ends = || limits.iter().flat_map(|l| &l.args()[1..]);
    if ends().any(|end| {
        facts(end).extended_real() != Some(true)
            || c.free_symbols(end).iter().any(|s| variables.contains(s))
    }) {
        return Ok(None);
    }
    let known = facts(f);
    let one_sign =
        known.extended_nonnegative() == Some(true) || known.extended_nonpositive() == Some(true);
    if !one_sign && !(ends().all(|end| facts(end).finite() == Some(true)) && bounded(f)) {
        return Ok(None);
    }
    let _active = Active(ACTIVE.replace(true));
    let found = crate::rule_based::within(WORK, || -> Result<Option<Expr>> {
        for first in 1..limits.len() {
            let mut order = limits.to_vec();
            order[..=first].rotate_right(1);
            let i = c.limits_new_(Compound::Integral, f, order, 1)?;
            let value = if is_integral(&i) {
                match c.integral_doit(&i, hints) {
                    Ok(value) => value,
                    Err(e) if crate::methods::has_given_up(&e, f) => {
                        let _ = crate::build::take_pending_error();
                        continue;
                    }
                    Err(e) => return Err(e),
                }
            } else {
                i
            };
            let open = post_order(std::slice::from_ref(&value))
                .iter()
                .any(is_integral)
                || crate::undefined(&value)
                || c.free_symbols(&value).iter().any(|s| variables.contains(s));
            if !open {
                return Ok(Some(value));
            }
        }
        Ok(None)
    });
    found.unwrap_or(Ok(None))
}

/// Whether `f` is bounded for finite real values of its symbols, in any
/// bounded region.
fn bounded(f: &Expr) -> bool {
    let known = facts(f);
    match f.node() {
        Node::Symbol(_) => known.extended_real() == Some(true),
        Node::Add(a) | Node::Mul(a) => a.iter().all(bounded),
        Node::Pow([base, power]) => {
            crate::assume::is_number(power)
                && facts(power).nonnegative() == Some(true)
                && bounded(base)
        }
        Node::Func(Func::Sin | Func::Cos, a) => facts(&a[0]).extended_real() == Some(true),
        Node::Func(Func::Sign | Func::Heaviside, a) => {
            facts(&a[0]).extended_real() == Some(true) && a[1..].iter().all(bounded)
        }
        Node::Func(
            Func::Abs | Func::Exp | Func::Sinh | Func::Cosh | Func::Tanh | Func::Min | Func::Max,
            a,
        ) => a.iter().all(bounded),
        Node::Func(Func::Piecewise, pairs) => pairs.iter().all(|p| bounded(&p.args()[0])),
        _ => crate::assume::is_number(f) && known.finite() == Some(true),
    }
}
