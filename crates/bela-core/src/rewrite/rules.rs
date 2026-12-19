//! Optional subject rules for built-in Func nodes, not an ExtFamily registry.
//! The kernel owns traversal, validation, Target and elementary fallbacks.
use std::sync::OnceLock;

use crate::{Context, Expr, Result};

use super::Target;

pub type SubjectRewrite = fn(&Context, &Expr, &[Expr], Target) -> Result<Option<Expr>>;
static SUBJECT_REWRITE: OnceLock<SubjectRewrite> = OnceLock::new();

/// Install the specialized recipes (first registration wins).
pub fn register_subject_rewrite(run: SubjectRewrite) {
    let _ = SUBJECT_REWRITE.set(run);
}

/// Missing optional recipes mean no rule, never a different successful rewrite.
pub fn rewrite_subject(
    cx: &Context,
    expr: &Expr,
    args: &[Expr],
    target: Target,
) -> Result<Option<Expr>> {
    match SUBJECT_REWRITE.get() {
        Some(run) => run(cx, expr, args, target),
        None => Err(crate::ext::required::missing(
            "bela-special",
            "subject rewrite",
        )),
    }
}
