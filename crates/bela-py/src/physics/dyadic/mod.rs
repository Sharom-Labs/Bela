//! Dyadic argument transport to the shared classical-vector implementation.
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};

fn call<'py>(
    name: &str,
    this: &Bound<'py, PyAny>,
    rest: &[&Bound<'py, PyAny>],
) -> PyResult<Bound<'py, PyAny>> {
    let args = std::iter::once(this.clone()).chain(rest.iter().map(|value| (*value).clone()));
    Ok(crate::native::call(
        this.py(),
        name,
        &PyTuple::new(this.py(), args.collect::<Vec<_>>())?,
        None,
    )?
    .into_bound(this.py()))
}
#[pyfunction]
fn _pd_check<'py>(value: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    call("_slim_ph4_dyadic_check", value, &[])
}
#[pyfunction]
fn _pd_arith<'py>(
    this: &Bound<'py, PyAny>,
    op: &str,
    other: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let method = match op {
        "add" => "__add__",
        "mul" => "__mul__",
        "div" => "__truediv__",
        "eq" => "__eq__",
        _ => return Err(pyo3::exceptions::PyValueError::new_err(op.to_owned())),
    };
    call(&format!("PhysicsDyadic.{method}"), this, &[other])
}
#[pyfunction]
fn _pd_outer<'py>(
    this: &Bound<'py, PyAny>,
    other: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    call("PhysicsVector.outer", this, &[other])
}
#[pyfunction]
fn _pd_product<'py>(
    this: &Bound<'py, PyAny>,
    other: &Bound<'py, PyAny>,
    op: &str,
) -> PyResult<Bound<'py, PyAny>> {
    call(&format!("PhysicsDyadic.{op}"), this, &[other])
}
#[pyfunction]
pub(crate) fn _pd_vector<'py>(
    this: &Bound<'py, PyAny>,
    other: &Bound<'py, PyAny>,
    op: &str,
) -> PyResult<Bound<'py, PyAny>> {
    let op = op.into_pyobject(this.py())?.into_any();
    call("_slim_ph4_vector_dyadic_product", this, &[other, &op])
}
#[pyfunction]
fn _pd_matrix<'py>(
    this: &Bound<'py, PyAny>,
    frame: &Bound<'py, PyAny>,
    second: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    call("PhysicsDyadic.to_matrix", this, &[frame, second])
}
#[pyfunction]
fn _pd_map<'py>(
    this: &Bound<'py, PyAny>,
    op: &str,
    args: &Bound<'py, PyTuple>,
    kwargs: &Bound<'py, PyDict>,
) -> PyResult<Bound<'py, PyAny>> {
    let values = std::iter::once(this.clone()).chain(args.iter());
    Ok(crate::native::call(
        this.py(),
        &format!("PhysicsDyadic.{op}"),
        &PyTuple::new(this.py(), values.collect::<Vec<_>>())?,
        Some(kwargs),
    )?
    .into_bound(this.py()))
}
#[pyfunction]
fn _pd_eval<'py>(this: &Bound<'py, PyAny>, prec: i64) -> PyResult<Bound<'py, PyAny>> {
    let prec = prec.into_pyobject(this.py())?.into_any();
    call("PhysicsDyadic._eval_evalf", this, &[&prec])
}
#[pyfunction]
fn _pd_format(
    this: &Bound<'_, PyAny>,
    printer: &Bound<'_, PyAny>,
    latex: bool,
) -> PyResult<String> {
    call(
        if latex {
            "PhysicsDyadic._latex"
        } else {
            "PhysicsDyadic._sympystr"
        },
        this,
        &[printer],
    )?
    .extract()
}
#[pyfunction]
fn _pd_pretty(this: &Bound<'_, PyAny>, printer: &Bound<'_, PyAny>) -> PyResult<String> {
    call("_slim_ph4_dyadic_pretty", this, &[printer])?.extract()
}
pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_pd_check, m)?)?;
    m.add_function(wrap_pyfunction!(_pd_arith, m)?)?;
    m.add_function(wrap_pyfunction!(_pd_outer, m)?)?;
    m.add_function(wrap_pyfunction!(_pd_product, m)?)?;
    m.add_function(wrap_pyfunction!(_pd_vector, m)?)?;
    m.add_function(wrap_pyfunction!(_pd_matrix, m)?)?;
    m.add_function(wrap_pyfunction!(_pd_map, m)?)?;
    m.add_function(wrap_pyfunction!(_pd_eval, m)?)?;
    m.add_function(wrap_pyfunction!(_pd_format, m)?)?;
    m.add_function(wrap_pyfunction!(_pd_pretty, m)?)?;
    Ok(())
}
