//! Asymptotic series: SymPy's `Order`, `series`/`nseries`, leading terms,
//! and limits (`limit`, `Limit`, the Gruntz algorithm).
//!
//! Ported from SymPy 1.14: `sympy/series/order.py`, `limits.py`,
//! `gruntz.py`, the series methods of `sympy/core/expr.py`, `add.py`,
//! `mul.py`, `power.py` and `function.py`, and the `_eval_nseries`,
//! `_eval_as_leading_term` and `taylor_term` methods of the elementary
//! functions. Copyright (c) SymPy Development Team, BSD-3-Clause.
//!
//! SymPy's numeric arguments (`n`, exponents, ...) are SymPy objects or
//! Python ints there; here they are expressions. Python's exceptions map
//! to [`Error`] variants (see [`Exc`]).

#![allow(clippy::too_many_arguments)]
#[allow(unused_imports)]
use crate::prelude::*;

mod auxiliary;
pub mod branch_cuts;
mod branch_side;
mod cache;
pub mod elementary;
pub mod gruntz;
mod hidden_zeros;
pub mod install;
pub mod inverse_recip;
pub mod leading;
pub mod limits;
pub mod local_minmax;
pub mod lseries;
pub mod nseries;
pub mod order;
mod order_at_zero;
mod parameter_signs;
pub mod perturbation;

mod positive_monomials;
pub use positive_monomials::positive_parameter_series;
pub mod regime;
pub mod relations;
pub mod residue;
pub mod special;
pub mod truncated;
mod vanishing_exponential;
pub use install::install_asymptotic;

use crate::assume::facts;
use crate::build::asymptotic::{Logx, SubsSetParts};
use crate::build::expr_series_support::*;
use crate::build::power_options::Combine;
use crate::order::sympy_args;
use crate::traverse::post_order;
use crate::{Compound, Context, Error, Expr, Func, Integer, Node, Number, Result, Special};
use bela_core::recursion::with_stack;

fn nonnegative_integer_literal(e: &Expr) -> bool {
    matches!(e.as_number(), Some(Number::Integer(n)) if !n.is_negative())
}

/// `n` for an order `-n` at which the incomplete gamma function has a pole.
/// The expansion has a factor for each pole up to it: only nearby ones.
fn gamma_pole(order: &Expr) -> Option<i64> {
    match order.as_number() {
        Some(Number::Integer(Integer::Small(k))) if (-20..=0).contains(k) => Some(-k),
        _ => None,
    }
}

thread_local! {
    /// The nesting depth of the recursive series and limit functions.
    static DEPTH: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Nesting of the guarded series and limit functions beyond which bela
/// raises `RecursionError` (as SymPy does at Python's recursion limit)
/// instead of overflowing the stack.
const MAX_DEPTH: usize = 160;

/// A level of recursion, released when dropped.
pub(crate) struct DepthGuard;

impl Drop for DepthGuard {
    fn drop(&mut self) {
        DEPTH.with(|d| d.set(d.get() - 1));
    }
}

/// Whether a series or limit is being computed.
fn is_nested() -> bool {
    DEPTH.get() > 0
}

/// Enter one level of recursion, or fail with `RecursionError`.
pub(crate) fn enter() -> Result<DepthGuard> {
    DEPTH.with(|d| {
        // The callers grow the native stack as needed. Only logical
        // recursion depth, not space left on this stack, limits the search.
        if d.get() >= MAX_DEPTH {
            return Err(Error::Unsupported(RECURSION_MSG.into()));
        }
        d.set(d.get() + 1);
        Ok(DepthGuard)
    })
}
