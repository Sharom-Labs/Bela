//! Explicit opt-in entry points. Never installed in kernel simplify hooks.
use crate::prelude::*;
use bela_core::{Context, Expr, Result, ext::simplify::SimplifyOpts};
use bela_result_traces::{Trace, capture_result};
pub(crate) trait TraceRecursion {
    fn trace_simplify_nested(&self, e: &Expr, opts: SimplifyOpts) -> Result<Expr>;
}
impl TraceRecursion for Context {
    fn trace_simplify_nested(&self, e: &Expr, opts: SimplifyOpts) -> Result<Expr> {
        crate::recursion::nested(|| self.trace_simplify_guarded(e, opts))?
    }
}
pub fn simplify(ctx: &Context, e: &Expr) -> Result<Trace> {
    capture_result(e, "simplify", || {
        ctx.trace_simplify_nested(e, SimplifyOpts::default())
    })
}
pub fn fu(ctx: &Context, e: &Expr) -> Result<Trace> {
    capture_result(e, "fu", || ctx.trace_fu(e))
}
pub fn trigsimp(ctx: &Context, e: &Expr) -> Result<Trace> {
    capture_result(e, "trigsimp", || {
        ctx.trace_trigsimp_run(e, "matching", false)
    })
}
pub fn rule(ctx: &Context, e: &Expr, name: &str) -> Result<Trace> {
    capture_result(e, "fu", || ctx.trace_fu_rule(name, e, 4, false))
}

#[cfg(test)]
#[path = "traces/tests.rs"]
mod tests;
