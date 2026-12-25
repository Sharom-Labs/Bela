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

/// What is known about an integrand between two limits.
pub enum Singular {
    /// The integral diverges.
    Divergent,
    /// The points inside, in order, where the integrand may be infinite or
    /// not smooth, and whether the integral is known to converge: no other
    /// point was missed, and it is integrable at each and at the ends.
    Points(Vec<Expr>, bool),
}

/// The singular points of the integrand `f` in `x` between two real limits.
pub type SingularFn = fn(&Context, &Expr, &Expr, [&Expr; 2]) -> Singular;

static SINGULAR: OnceLock<SingularFn> = OnceLock::new();

/// Register the integration subsystem's search for singular points.
pub fn register_singular_points(find: SingularFn) {
    let _ = SINGULAR.set(find);
}

/// The singular points of `f` between the `limits`; nothing is known without
/// the integration subsystem.
pub fn singular_points(c: &Context, f: &Expr, x: &Expr, limits: [&Expr; 2]) -> Singular {
    match SINGULAR.get() {
        Some(find) => find(c, f, x, limits),
        None => Singular::Points(vec![], false),
    }
}
