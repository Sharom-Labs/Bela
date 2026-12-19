//! Bindings for the ordinals (`bela_sets::ordinals`).
#[allow(unused_imports)]
use bela_sets::prelude::*;

use pyo3::prelude::*;

use super::super::{Out, ctx, err, require};

/// The terms of an ordinal.
#[pyfunction]
fn _ordinal_terms(o: &Bound<'_, PyAny>) -> PyResult<Vec<Out>> {
    let o = require(o)?;
    Ok(ctx().ordinal_terms(&o).into_iter().map(Out).collect())
}

/// An ordinal's `"leading_term"` or `"trailing_term"`.
#[pyfunction]
fn _ordinal_term(which: &str, o: &Bound<'_, PyAny>) -> PyResult<Out> {
    let o = require(o)?;
    bela_sets::slim_t1::ordinal_term(ctx(), which, &o)
        .map(Out)
        .map_err(err)
}

/// An ordinal's `"is_successor_ordinal"` or `"is_limit_ordinal"`.
#[pyfunction]
fn _ordinal_is(which: &str, o: &Bound<'_, PyAny>) -> PyResult<bool> {
    let o = require(o)?;
    Ok(bela_sets::slim_t1::ordinal_is(ctx(), which, &o))
}

/// `str(o)` of an ordinal.
#[pyfunction]
fn _ordinal_str(o: &Bound<'_, PyAny>) -> PyResult<String> {
    let o = require(o)?;
    Ok(ctx().ordinal_str(&o))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_ordinal_terms, m)?)?;
    m.add_function(wrap_pyfunction!(_ordinal_term, m)?)?;
    m.add_function(wrap_pyfunction!(_ordinal_is, m)?)?;
    m.add_function(wrap_pyfunction!(_ordinal_str, m)?)?;
    Ok(())
}
