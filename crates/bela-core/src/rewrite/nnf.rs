//! Kernel-owned normal-form delegates; Boolean algorithms live in logic.
use std::sync::OnceLock;

use crate::{Context, Expr, Result};

pub type ToNnf = fn(&Context, &Expr, bool) -> Result<Expr>;
static TO_NNF: OnceLock<ToNnf> = OnceLock::new();

/// Register normal-form conversion independently of Boolean minimization.
pub fn register_to_nnf(run: ToNnf) {
    let _ = TO_NNF.set(run);
}

impl Context {
    /// `to_nnf(e)` (with `simplify=True`).
    pub fn to_nnf(&self, e: &Expr) -> Result<Expr> {
        self.to_nnf_opt(e, true)
    }

    /// `to_nnf(e, simplify)`; ownership is checked before service dispatch.
    pub fn to_nnf_opt(&self, e: &Expr, simplify: bool) -> Result<Expr> {
        self.check(e)?;
        let run = TO_NNF.get().ok_or_else(|| {
            crate::ext::required::missing(
                "bela-logic",
                "to_nnf: the logic subsystem is not installed",
            )
        })?;
        run(self, e, simplify)
    }
}
