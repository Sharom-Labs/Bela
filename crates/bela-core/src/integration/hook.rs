//! `Integral.doit`, for kernel code that integrates (the generic `doit`,
//! `Sum`'s and `Product`'s `limits_doit`, series, probability, ...). The
//! integration subsystem (`bela-integrals`) registers the implementation.

use std::sync::OnceLock;

use super::IntegralHints;
use crate::error::Result;
use crate::expr::{Context, Expr};

/// `Integral.doit(**hints)` of an `Integral` node.
pub type DoitFn = fn(&Context, &Expr, &IntegralHints) -> Result<Expr>;

static DOIT: OnceLock<DoitFn> = OnceLock::new();

/// Register the integration subsystem's `Integral.doit` (the first
/// registration wins).
pub fn register_doit(doit: DoitFn) {
    let _ = DOIT.set(doit);
}

/// `e.doit(**hints)` of the `Integral` `e`, through the registered
/// integration subsystem.
pub fn doit(c: &Context, e: &Expr, hints: &IntegralHints) -> Result<Expr> {
    match DOIT.get() {
        Some(f) => f(c, e, hints),
        None => Err(crate::ext::required::missing(
            "bela-integrals",
            "Integral.doit: integration is not installed",
        )),
    }
}
