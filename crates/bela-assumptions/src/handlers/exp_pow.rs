//! The `expr.base == E` branches of the `Pow` handlers (`E**x` is how
//! `exp(x)` is built with `global_parameters.exp_is_pow`).
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::order::over_i_pi;
use super::{Next, Step, Value, unknown, yes};
use crate::Result;
use crate::ask::Asker;
use crate::assume::is_number;
use crate::expr::Expr;
use crate::predicate::Pred;

/// The `Pow` handler of `p` for `e = E**x`, or `None` where it has no
/// branch for the base `E` (the general `Pow` handler then runs).
pub fn handler(a: &Asker, p: Pred, e: &Expr, x: &Expr) -> Result<Option<Step>> {
    Ok(Some(match p {
        Pred::Rational => {
            if a.askp(Pred::Rational, x)? == Some(true) {
                Value(a.askp(Pred::Zero, x)?)
            } else {
                unknown()?
            }
        }
        Pred::Real if !is_number(e) => {
            let q = a.q(Pred::Integer, &over_i_pi(a, x));
            Value(a.ask_or(vec![q, a.q(Pred::Real, x)])?)
        }
        Pred::Hermitian if !is_number(e) => {
            if a.askp(Pred::Hermitian, x)? == Some(true) {
                yes(true)?
            } else {
                Next
            }
        }
        Pred::Complex | Pred::Finite => super::calculus::exp_finite(a, x, p)?,
        Pred::Imaginary if !is_number(e) => super::sets::imaginary_exp(a, x)?,
        Pred::Algebraic => {
            if a.askp(Pred::Algebraic, x)? == Some(true) {
                Value(a.askp(Pred::Zero, x)?)
            } else {
                unknown()?
            }
        }
        Pred::Negative => {
            if a.askp(Pred::Real, x)? == Some(true) {
                yes(false)?
            } else {
                unknown()?
            }
        }
        Pred::Positive => super::order::positive_exp(a, x)?,
        _ => return Ok(None),
    }))
}
