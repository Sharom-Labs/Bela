//! `solve(eqs, symbols, dict=True)` as a list of dicts, for callers that
//! invert a transformation (`CoordSystem._solve_inverse`, the curvilinear
//! coordinate systems of `vector`).
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use super::{Sol, SolveFlags, SolveOutput};
use crate::error::{Error, Result};
use crate::expr::Expr;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SolveDictsContext {
    /// `solve([s - e for s, e in zip(sym2, exprs)], list(sym1), dict=True)`.
    fn solve_dicts(&self, sym1: &[Expr], sym2: &[Expr], exprs: &[Expr]) -> Result<Vec<Sol>>;
}

impl SolveDictsContext for crate::Context {
    fn solve_dicts(&self, sym1: &[Expr], sym2: &[Expr], exprs: &[Expr]) -> Result<Vec<Sol>> {
        let eqs = sym2
            .iter()
            .zip(exprs)
            .map(|(s, e)| self.sub(s, e))
            .collect::<Result<Vec<_>>>()?;
        let flags = SolveFlags {
            dict: true,
            ..SolveFlags::default()
        };
        match self.solve(eqs, false, sym1.to_vec(), true, flags)? {
            SolveOutput::Dicts(d) => Ok(d),
            SolveOutput::Dict(d) => Ok(vec![d]),
            // The solver's empty result is [], including with dict=True.
            SolveOutput::Exprs(values) if values.is_empty() => Ok(vec![]),
            other => Err(Error::Unsupported(format!(
                "solve(..., dict=True) gave {other:?}"
            ))),
        }
    }
}
