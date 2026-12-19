//! The numeric helpers of the handlers: `expr.round()`, `equals(0)`,
//! `evalf(2)` with its precision test, and the sign tests of
//! `_PositivePredicate_number` and friends.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::Result;
use crate::build::evalf::EvalfOptions;
use crate::build::round_half_even;
use crate::expr::{Context, Expr, Node, Special};
use crate::number::Integer;
use bela_core::ext::certified_sign::{certified_ordering, untrusted_evaluation};

pub use crate::traverse::has_float;

/// `e.evalf(2)` as a number, when it is one.
pub fn evalf2(ctx: &Context, e: &Expr) -> Option<Expr> {
    if e.as_number().is_some() {
        return Some(e.clone());
    }
    let v = ctx.evalf(e, 2, &EvalfOptions::default()).ok()?;
    Some(v)
}

/// Whether an evaluated number is significant (`_prec != 1`): exact
/// numbers are, and so are Floats unless their precision is 1.
pub fn significant(e: &Expr) -> bool {
    match e.node() {
        Node::Number(n) => n.prec() != 1,
        Node::Special(_) => true,
        _ => false,
    }
}

/// The sign of an evaluated real number: `Some(Ordering)` against zero.
pub fn sign_of(e: &Expr) -> Option<std::cmp::Ordering> {
    use std::cmp::Ordering::*;
    match e.node() {
        Node::Number(n) => Some(if n.is_zero() {
            Equal
        } else if n.is_negative() {
            Less
        } else {
            Greater
        }),
        Node::Special(Special::Infinity) => Some(Greater),
        Node::Special(Special::NegativeInfinity) => Some(Less),
        _ => None,
    }
}

/// `int(e.round())` for a number: `None` where SymPy raises `TypeError`
/// (a complex number, or a value that doesn't evaluate).
pub fn round_int(ctx: &Context, e: &Expr) -> Option<Integer> {
    if let Some(n) = e.as_number() {
        return round_half_even(n);
    }
    let v = ctx.evalf(e, 30, &EvalfOptions::default()).ok()?;
    round_half_even(v.as_number()?)
}

/// `(e - i).equals(0)`.
pub fn equals_int(ctx: &Context, e: &Expr, i: &Integer) -> Result<Option<bool>> {
    let d = ctx.sub_(e, &ctx.integer(i.clone()));
    ctx.equals(&d, &ctx.int(0))
}

/// Whether `e` is `S.NaN`.
pub fn is_nan(e: &Expr) -> bool {
    matches!(e.node(), Node::Special(Special::NaN))
}

/// `_PositivePredicate_number` (`positive`) and
/// `_NegativePredicate_number`: the sign of a number from its real and
/// imaginary parts evaluated to 2 digits.
pub fn number_sign(ctx: &Context, e: &Expr, positive: bool) -> Result<Option<bool>> {
    use std::cmp::Ordering::*;
    let (r, i) = ctx.as_real_imag_pub(e)?;
    if !positive && (is_nan(&r) || is_nan(&i)) {
        return Ok(None);
    }
    let test = |r: &Expr| -> Option<bool> {
        let v = evalf2(ctx, r)?;
        if !significant(&v) {
            return None;
        }
        let s = if untrusted_evaluation(r, &v) {
            // A rounded 0 or oo: only a certified enclosure decides.
            certified_ordering(r)?
        } else {
            sign_of(&v)?
        };
        Some(if positive { s == Greater } else { s == Less })
    };
    if i.is_zero() || matches!(i.as_number(), Some(n) if n.is_zero()) {
        return Ok(test(&r));
    }
    let Some(iv) = evalf2(ctx, &i) else {
        return Ok(None);
    };
    if significant(&iv) {
        if sign_of(&iv) != Some(Equal) {
            return Ok(Some(false));
        }
        return Ok(test(&r));
    }
    Ok(None)
}

/// `not x` for an evaluated number (`x == 0`).
pub fn is_zero_number(e: &Expr) -> bool {
    matches!(e.as_number(), Some(n) if n.is_zero())
}
