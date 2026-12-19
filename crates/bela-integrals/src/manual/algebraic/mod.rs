//! Powers, quadratics and square roots: `power_rule`, `exp_rule`,
//! `nested_pow_rule`, `inverse_trig_rule`, `quadratic_denom_rule`,
//! `sqrt_linear_rule` and `sqrt_quadratic_rule`, with
//! `_add_degenerate_step`.
//!
//! Ported from SymPy 1.14 (`sympy/integrals/manualintegrate.py`),
//! Copyright (c) SymPy Development Team, BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

pub mod power;
pub mod quadratic;
pub mod sqrt;

use crate::error::{Error, Result};
use crate::expr::Expr;

use super::util::mget;

fn key_err(w: &str) -> Error {
    Error::Key(w.into())
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait ManualAlgebraicContextInternal {
    /// `match[w]`, or SymPy's `KeyError`.
    fn mreq(&self, m: &crate::build::matching::Repl, w: &Expr) -> Result<Expr>;
}

impl ManualAlgebraicContextInternal for crate::Context {
    fn mreq(&self, m: &crate::build::matching::Repl, w: &Expr) -> Result<Expr> {
        mget(m, w).ok_or_else(|| key_err(&w.to_string()))
    }
}
