//! Shared expression helpers used by the differential and algebraic solvers.

pub use bela_solvers::ode_helpers::*;

use crate::Result;
use crate::build::simplification_options::NsimplifyOpts;
use crate::expr::{Context, Expr};

/// The expression with the decimal value of each floating-point number.
pub fn exact_floats(c: &Context, e: &Expr) -> Result<Expr> {
    c.nsimplify(
        e,
        &NsimplifyOpts {
            rational: Some(true),
            ..NsimplifyOpts::default()
        },
    )
}
