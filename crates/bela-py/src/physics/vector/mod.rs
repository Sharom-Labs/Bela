//! Classical-vector argument codecs; mechanics uses the shared kinematics bridge.
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};
fn call<'py>(
    name: &str,
    this: &Bound<'py, PyAny>,
    rest: &[&Bound<'py, PyAny>],
) -> PyResult<Bound<'py, PyAny>> {
    let values = std::iter::once(this.clone()).chain(rest.iter().map(|value| (*value).clone()));
    Ok(crate::native::call(
        this.py(),
        name,
        &PyTuple::new(this.py(), values.collect::<Vec<_>>())?,
        None,
    )?
    .into_bound(this.py()))
}
#[pyfunction]
fn _pv_check<'py>(value: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    call("_slim_ph4_vector_check", value, &[])
}
#[pyfunction]
fn _pv_arith<'py>(
    this: &Bound<'py, PyAny>,
    op: &str,
    other: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let op = op.into_pyobject(this.py())?.into_any();
    call("_slim_ph4_vector_arithmetic", this, &[&op, other])
}
#[pyfunction]
fn _pv_hash(this: &Bound<'_, PyAny>) -> PyResult<isize> {
    call("PhysicsVector.__hash__", this, &[])?.extract()
}
#[pyfunction]
fn _pv_map<'py>(
    this: &Bound<'py, PyAny>,
    op: &str,
    args: &Bound<'py, PyTuple>,
    kwargs: &Bound<'py, PyDict>,
) -> PyResult<Bound<'py, PyAny>> {
    let values = std::iter::once(this.clone()).chain(args.iter());
    Ok(crate::native::call(
        this.py(),
        &format!("PhysicsVector.{op}"),
        &PyTuple::new(this.py(), values.collect::<Vec<_>>())?,
        Some(kwargs),
    )?
    .into_bound(this.py()))
}
#[pyfunction]
fn _pv_extra<'py>(
    this: &Bound<'py, PyAny>,
    op: &str,
    other: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let (name, rest) = match op {
        "normalize" => ("PhysicsVector.normalize", vec![]),
        "matrix" => ("PhysicsVector.to_matrix", vec![other]),
        "cross" => ("PhysicsVector.cross", vec![other]),
        _ => return Err(pyo3::exceptions::PyValueError::new_err(op.to_owned())),
    };
    call(name, this, &rest)
}
#[pyfunction]
fn _pv_eval<'py>(this: &Bound<'py, PyAny>, prec: i64) -> PyResult<Bound<'py, PyAny>> {
    let prec = prec.into_pyobject(this.py())?.into_any();
    call("PhysicsVector._eval_evalf", this, &[&prec])
}
#[pyfunction]
fn _pv_separate<'py>(this: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    call("PhysicsVector.separate", this, &[])
}
#[pyfunction]
fn _pv_format(
    this: &Bound<'_, PyAny>,
    printer: &Bound<'_, PyAny>,
    latex: bool,
    order: bool,
) -> PyResult<String> {
    if latex {
        call("PhysicsVector._latex", this, &[printer])?.extract()
    } else {
        let order = order.into_pyobject(this.py())?.to_owned().into_any();
        call("PhysicsVector._sympystr", this, &[printer, &order])?.extract()
    }
}
#[pyfunction]
fn _pv_pretty<'py>(
    this: &Bound<'py, PyAny>,
    printer: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    call("PhysicsVector._pretty", this, &[printer])
}
pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_pv_check, m)?)?;
    m.add_function(wrap_pyfunction!(_pv_arith, m)?)?;
    m.add_function(wrap_pyfunction!(_pv_hash, m)?)?;
    m.add_function(wrap_pyfunction!(_pv_map, m)?)?;
    m.add_function(wrap_pyfunction!(_pv_extra, m)?)?;
    m.add_function(wrap_pyfunction!(_pv_eval, m)?)?;
    m.add_function(wrap_pyfunction!(_pv_separate, m)?)?;
    m.add_function(wrap_pyfunction!(_pv_format, m)?)?;
    m.add_function(wrap_pyfunction!(_pv_pretty, m)?)?;
    Ok(())
}
