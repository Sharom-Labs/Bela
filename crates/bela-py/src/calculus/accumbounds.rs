//! Bindings for `AccumulationBounds` (`bela_core::calculus::accumbounds`),
//! used by `python/sympy_bela/calculus/accumulationbounds.py`.

use pyo3::prelude::*;

use crate::{Out, ctx, err, require};

/// `AccumBounds(min, max)`.
#[pyfunction]
fn _accum_new(min: &Bound<'_, PyAny>, max: &Bound<'_, PyAny>) -> PyResult<Out> {
    let (a, b) = (require(min)?, require(max)?);
    ctx().accum_new(&a, &b).map(Out).map_err(err)
}

/// `a <op> b` as Python evaluates it with bounds on either side, `op`
/// one of `"add"`, `"sub"`, `"mul"`, `"truediv"` and `"pow"`.
#[pyfunction]
fn _accum_binop(op: &str, a: &Bound<'_, PyAny>, b: &Bound<'_, PyAny>) -> PyResult<Out> {
    let (a, b) = (require(a)?, require(b)?);
    bela_native::ops::slim_ca1_rewrite::accum(op, &a, &b)
        .map(Out)
        .map_err(err)
}

/// `-s`.
#[pyfunction]
fn _accum_neg(s: &Bound<'_, PyAny>) -> PyResult<Out> {
    ctx().accum_neg(&require(s)?).map(Out).map_err(err)
}

/// `abs(s)`.
#[pyfunction]
fn _accum_abs(s: &Bound<'_, PyAny>) -> PyResult<Out> {
    ctx().accum_abs(&require(s)?).map(Out).map_err(err)
}

/// `other in s`.
#[pyfunction]
fn _accum_contains(s: &Bound<'_, PyAny>, other: &Bound<'_, PyAny>) -> PyResult<bool> {
    let (s, o) = (require(s)?, require(other)?);
    ctx().accum_contains(&s, &o).map_err(err)
}

/// `s.intersection(other)`.
#[pyfunction]
fn _accum_intersection(s: &Bound<'_, PyAny>, other: &Bound<'_, PyAny>) -> PyResult<Option<Out>> {
    let (s, o) = (require(s)?, require(other)?);
    ctx()
        .accum_intersection(&s, &o)
        .map(|r| r.map(Out))
        .map_err(err)
}

/// `s.union(other)`.
#[pyfunction]
fn _accum_union(s: &Bound<'_, PyAny>, other: &Bound<'_, PyAny>) -> PyResult<Option<Out>> {
    let (s, o) = (require(s)?, require(other)?);
    ctx().accum_union(&s, &o).map(|r| r.map(Out)).map_err(err)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_accum_new, m)?)?;
    m.add_function(wrap_pyfunction!(_accum_binop, m)?)?;
    m.add_function(wrap_pyfunction!(_accum_neg, m)?)?;
    m.add_function(wrap_pyfunction!(_accum_abs, m)?)?;
    m.add_function(wrap_pyfunction!(_accum_contains, m)?)?;
    m.add_function(wrap_pyfunction!(_accum_intersection, m)?)?;
    m.add_function(wrap_pyfunction!(_accum_union, m)?)?;
    Ok(())
}
