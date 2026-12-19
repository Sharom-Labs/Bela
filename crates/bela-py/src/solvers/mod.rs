//! Adapter shells for solvers not yet retired by the serial slimming cleanup.
use pyo3::prelude::*;
use bela_core::Expr;

use super::Out;

mod bivariate;
mod diophantine;
mod ode;
mod polysys;
mod systems;

pub(crate) fn outs(v: Vec<Expr>) -> Vec<Out> {
    v.into_iter().map(Out).collect()
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    ode::register(m)?;
    systems::register(m)?;
    bivariate::register(m)?;
    polysys::register(m)?;
    diophantine::register(m)?;
    Ok(())
}
