//! Bindings for sets (`bela_sets`), used by `python/sympy_bela/sets.py`.
use bela_sets::prelude::ByNameContext as _;
use bela_sets::prelude::ContainsContext as _;
use bela_sets::prelude::PropsContext as _;
#[allow(unused_imports)]
use bela_sets::prelude::*;

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use super::{Out, ctx, err, exprs, require};

mod fancysets;
mod ordinals;
mod powerset;
mod setexpr;

/// A singleton set by class name (`"Reals"`, ...).
#[pyfunction]
fn _set_singleton(name: &str) -> PyResult<Out> {
    bela_sets::slim_t1::singleton(ctx(), name)
        .map(Out)
        .map_err(|e| PyValueError::new_err(e.to_string()))
}

/// A set (or `Contains`) by class name, evaluated as its class does or
/// built as given.
#[pyfunction]
#[pyo3(signature = (name, args, evaluate=true))]
fn _set_new(py: Python<'_>, name: &str, args: &Bound<'_, PyAny>, evaluate: bool) -> PyResult<Out> {
    let k = bela_sets::slim_t1::class(name).map_err(|e| PyValueError::new_err(e.to_string()))?;
    let a = exprs(args)?;
    let c = ctx();
    let r = py.detach(|| c.set_new(k, a, evaluate));
    r.map(Out).map_err(err)
}

/// The elements of an iterable set, in iteration order.
#[pyfunction]
fn _set_elements(py: Python<'_>, s: &Bound<'_, PyAny>) -> PyResult<Vec<Out>> {
    let s = require(s)?;
    let c = ctx();
    py.detach(|| c.set_elements(&s))
        .map(|v| v.into_iter().map(Out).collect())
        .map_err(err)
}

/// `Range[i]`.
#[pyfunction]
fn _range_getitem(s: &Bound<'_, PyAny>, i: i64) -> PyResult<Out> {
    let s = require(s)?;
    ctx().range_getitem(&s, i).map(Out).map_err(err)
}

/// `ProductSet.as_relational(*symbols)`.
#[pyfunction]
fn _product_set_as_relational(s: &Bound<'_, PyAny>, xs: &Bound<'_, PyAny>) -> PyResult<Out> {
    let s = require(s)?;
    let xs = exprs(xs)?;
    ctx()
        .product_set_as_relational(&s, &xs)
        .map(Out)
        .map_err(err)
}

/// `s._contains(other)`: a Boolean, or None when unknown.
#[pyfunction]
fn _set_contains_raw(s: &Bound<'_, PyAny>, other: &Bound<'_, PyAny>) -> PyResult<Option<Out>> {
    let (s, o) = (require(s)?, require(other)?);
    ctx()
        .set_contains_raw(&s, &o)
        .map(|r| r.map(Out))
        .map_err(err)
}

/// `Intersection._handle_finite_sets(args)`.
#[pyfunction]
fn _handle_finite_sets(args: &Bound<'_, PyAny>) -> PyResult<Option<Out>> {
    let a = exprs(args)?;
    ctx()
        .intersection_finite_sets(&a)
        .map(|r| r.map(Out))
        .map_err(err)
}

/// `e` with each `Reals` written as `Interval(-oo, oo)`, which SymPy
/// treats as equal (and hashes alike).
#[pyfunction]
fn _set_normal(e: &Bound<'_, PyAny>) -> PyResult<Out> {
    let e = require(e)?;
    Ok(Out(ctx().reals_as_interval(&e)))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    fancysets::register(m)?;
    powerset::register(m)?;
    ordinals::register(m)?;
    setexpr::register(m)?;
    m.add_function(wrap_pyfunction!(_set_contains_raw, m)?)?;
    m.add_function(wrap_pyfunction!(_handle_finite_sets, m)?)?;
    m.add_function(wrap_pyfunction!(_set_normal, m)?)?;
    m.add_function(wrap_pyfunction!(_set_singleton, m)?)?;
    m.add_function(wrap_pyfunction!(_set_new, m)?)?;
    m.add_function(wrap_pyfunction!(_set_elements, m)?)?;
    m.add_function(wrap_pyfunction!(_range_getitem, m)?)?;
    m.add_function(wrap_pyfunction!(_product_set_as_relational, m)?)?;
    Ok(())
}
