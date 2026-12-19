//! Helpers shared with the solvers: `as_independent` for sums and
//! products, and the real `solveset` entry points the inequality solver
//! and the calculus utilities call (`bela_core::solvers` has the rest).
//!
//! Copyright (c) SymPy Development Team, BSD-3-Clause (ported code).
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::Result;
use crate::expr::Expr;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait SolveContext {
    /// `solveset(f, x, S.Reals)`.
    fn solveset_real(&self, f: &Expr, x: &Expr) -> Result<Expr>;
}

impl SolveContext for crate::Context {
    fn solveset_real(&self, f: &Expr, x: &Expr) -> Result<Expr> {
        crate::install();
        crate::ext::solve::solveset(self, f, x, &self.reals())
    }
}

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub(crate) trait SolveContextInternal {
    /// `denoms(eq, x)`.
    fn denoms(&self, eq: &Expr, x: &Expr) -> Vec<Expr>;
}

impl SolveContextInternal for crate::Context {
    fn denoms(&self, eq: &Expr, x: &Expr) -> Vec<Expr> {
        crate::install();
        self.denoms_of(eq, std::slice::from_ref(x))
    }
}
