//! Bindings for `Lambda` (`bela_core::lambda`), `ImageSet` and the
//! complex regions (`bela_sets::fancysets`).
use bela_sets::prelude::FancysetsComplexRegionContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use super::super::{Out, ctx, err, require};

fn outs(v: Vec<bela_core::Expr>) -> Vec<Out> {
    v.into_iter().map(Out).collect()
}

/// `Lambda(signature, expr)` (the signature a `Tuple`).
#[pyfunction]
fn _lambda_new(sig: &Bound<'_, PyAny>, expr: &Bound<'_, PyAny>) -> PyResult<Out> {
    let (s, e) = (require(sig)?, require(expr)?);
    ctx().lambda_new(&s, &e).map(Out).map_err(err)
}

/// `S.IdentityFunction`.
#[pyfunction]
fn _identity_function() -> Out {
    Out(ctx().identity_function())
}

/// `(signature, expr)` of a `Lambda`.
#[pyfunction]
fn _lambda_parts(l: &Bound<'_, PyAny>) -> PyResult<(Out, Out)> {
    let l = require(l)?;
    let (s, e) = ctx().lambda_parts(&l).map_err(err)?;
    Ok((Out(s), Out(e)))
}

/// `Lambda.variables`.
#[pyfunction]
fn _lambda_variables(l: &Bound<'_, PyAny>) -> PyResult<Vec<Out>> {
    let l = require(l)?;
    ctx().lambda_variables(&l).map(outs).map_err(err)
}

/// `ComplexRegion(sets, polar)`.
#[pyfunction]
fn _complex_region(py: Python<'_>, sets: &Bound<'_, PyAny>, polar: bool) -> PyResult<Out> {
    let s = require(sets)?;
    let c = ctx();
    py.detach(|| c.complex_region(&s, polar))
        .map(Out)
        .map_err(err)
}

/// `ComplexRegion.psets` or `.variables`.
#[pyfunction]
fn _complex_region_list(op: &str, s: &Bound<'_, PyAny>) -> PyResult<Vec<Out>> {
    let s = require(s)?;
    let operation = bela_sets::slim_t1::complex_region_operation(op)
        .map_err(|e| PyValueError::new_err(e.to_string()))?;
    operation(ctx(), &s).map(outs).map_err(err)
}

/// `normalize_theta_set(theta)`.
#[pyfunction]
fn _normalize_theta_set(py: Python<'_>, theta: &Bound<'_, PyAny>) -> PyResult<Out> {
    let t = require(theta)?;
    let c = ctx();
    py.detach(|| c.normalize_theta_set(&t))
        .map(Out)
        .map_err(err)
}

/// `uniquely_named_symbol(sym, expr)`: `sym`, or a symbol whose name has
/// enough underscores not to clash with `expr`.
#[pyfunction]
fn _uniquely_named_symbol(sym: &Bound<'_, PyAny>, expr: &Bound<'_, PyAny>) -> PyResult<Out> {
    let (s, e) = (require(sym)?, require(expr)?);
    bela_sets::slim_t1::uniquely_named_symbol(ctx(), &s, &e)
        .map(Out)
        .map_err(|e| PyValueError::new_err(e.to_string()))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_lambda_new, m)?)?;
    m.add_function(wrap_pyfunction!(_identity_function, m)?)?;
    m.add_function(wrap_pyfunction!(_lambda_parts, m)?)?;
    m.add_function(wrap_pyfunction!(_lambda_variables, m)?)?;
    m.add_function(wrap_pyfunction!(_complex_region, m)?)?;
    m.add_function(wrap_pyfunction!(_complex_region_list, m)?)?;
    m.add_function(wrap_pyfunction!(_normalize_theta_set, m)?)?;
    m.add_function(wrap_pyfunction!(_uniquely_named_symbol, m)?)?;
    Ok(())
}
