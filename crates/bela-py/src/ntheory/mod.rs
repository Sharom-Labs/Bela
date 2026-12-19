//! Bindings for `bela-ntheory`, one file per `sympy.ntheory` submodule.
//! Integer arguments arrive validated by the `sympy_bela.ntheory` package.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

mod elliptic;
mod factor;
mod generate;
mod misc;
mod primetest;
mod qs;
mod residue;
pub(crate) mod sieve;

pub(crate) use factor::factor_cache_hooks;
use factor::with_factor_cache;

pub(crate) fn ve(m: String) -> PyErr {
    PyValueError::new_err(m)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    generate::register(m)?;
    primetest::register(m)?;
    factor::register(m)?;
    residue::register(m)?;
    misc::register(m)?;
    qs::register(m)?;
    elliptic::register(m)?;
    Ok(())
}
