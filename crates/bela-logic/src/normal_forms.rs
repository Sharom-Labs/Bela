//! Normal-form installation, independent of the Boolean minimization service.
#[allow(unused_imports)]
use crate::prelude::*;

/// Install NNF conversion (idempotent, first registration wins).
pub fn install() {
    bela_core::rewrite::register_to_nnf(|cx, expr, simplify| cx.logic_to_nnf_opt(expr, simplify));
}
