//! Registration of `simplify` and `trigsimp` with the kernel
//! (`crate::ext::simplify`) and of their memos with the subsystem
//! lifecycle. The bindings call [`install`] at start-up (the Python
//! module's init, `bela_context_new` and `bela_context_global`); Rust
//! code that simplifies without a binding calls it first, or gets
//! `Unsupported("simplify: the simplification subsystem is not installed")`.
#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::Once;

use crate::error::Result;
use crate::expr::{Context, Expr};
use crate::ext::lifecycle::{self, Subsystem};
use crate::ext::simplify::FuStep;
use crate::settings::SimplifyOpts;

fn simplify(c: &Context, e: &Expr, opts: SimplifyOpts) -> Result<Expr> {
    c.simplify_run(e, opts)
}

fn trigsimp(c: &Context, e: &Expr, method: &str, inverse: bool) -> Result<Expr> {
    c.trigsimp_run(e, method, inverse)
}

fn fu_step(c: &Context, step: FuStep, e: &Expr) -> Result<Expr> {
    match step {
        FuStep::Tr1 => c.tr1(e),
        FuStep::Tr2 => c.tr2(e),
        FuStep::Tr10 => c.tr10(e, true),
        FuStep::SincosToSum => c.sincos_to_sum(e),
    }
}

struct Simplification;

impl Subsystem for Simplification {
    fn clear_thread_memos(&self) {
        super::trigsimp::clear_memo();
        super::fu::rule_memo::clear_memo();
        super::simplify::clear_memo();
    }
}

static SIMPLIFICATION: Simplification = Simplification;

/// Register the simplification subsystem with the kernel (idempotent).
/// Standalone compositions that use numeric witnesses or hyperexpand must
/// also install `bela_evalf::install()`; the full engine installs both.
pub fn install() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        crate::hyperexpand::install();
        crate::install_residual();
        // The assumptions' certified sign test (ball evaluator).
        bela_result_traces::install_ball_eval();
        crate::ext::simplify::register(simplify);
        crate::ext::simplify::register_trigsimp(trigsimp);
        crate::ext::simplify::register_fu_step(fu_step);
        crate::ext::simplify::register_polynomial_stages(
            |c, e, deep, combine, force| c.powsimp_run(e, deep, combine, force),
            |c, e| c.factor_nc(e),
        );
        lifecycle::register(&SIMPLIFICATION);
    });
}
