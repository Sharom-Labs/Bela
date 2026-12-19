//! Boolean minimization service, separate from kernel Boolean construction.
//! Piecewise folding imports simplify_logic lazily in SymPy too.
use std::sync::OnceLock;

use crate::error::Result;
use crate::expr::{Context, Expr};

pub type SimplifyLogic =
    fn(&Context, &Expr, Option<bool>, bool, bool, Option<&Expr>) -> Result<Expr>;

static SIMPLIFY_LOGIC: OnceLock<SimplifyLogic> = OnceLock::new();

/// Install the Boolean algorithm service (first registration wins).
pub fn register(simplify: SimplifyLogic) {
    let _ = SIMPLIFY_LOGIC.set(simplify);
}

impl Context {
    /// `simplify_logic`: form is Some(true) for CNF, Some(false) for DNF.
    pub fn simplify_logic(
        &self,
        expr: &Expr,
        form: Option<bool>,
        deep: bool,
        force: bool,
        dontcare: Option<&Expr>,
    ) -> Result<Expr> {
        let run = SIMPLIFY_LOGIC.get().ok_or_else(|| {
            crate::ext::required::missing(
                "bela-logic",
                "simplify_logic: the logic subsystem is not installed",
            )
        })?;
        run(self, expr, form, deep, force, dontcare)
    }
}
