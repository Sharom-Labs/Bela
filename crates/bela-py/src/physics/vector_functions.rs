//! Reference-frame/vector argument transport to shared operations.
use pyo3::prelude::*;
#[pyfunction]
pub(super) fn _vector_express<'py>(
    expr: &Bound<'py, PyAny>,
    frame: &Bound<'py, PyAny>,
    second: &Bound<'py, PyAny>,
    variables: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let variables = variables.into_pyobject(expr.py())?.to_owned().into_any();
    super::frame::call("_slim_ph4_express", expr, &[frame, second, &variables])
}
#[pyfunction]
fn _vector_time<'py>(
    expr: &Bound<'py, PyAny>,
    frame: &Bound<'py, PyAny>,
    order: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    super::frame::call("_slim_ph4_time", expr, &[frame, order])
}
#[pyfunction]
fn _vector_diff<'py>(
    this: &Bound<'py, PyAny>,
    var: &Bound<'py, PyAny>,
    frame: &Bound<'py, PyAny>,
    in_dcm: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let in_dcm = in_dcm.into_pyobject(this.py())?.to_owned().into_any();
    super::frame::call("_slim_ph4_diff", this, &[var, frame, &in_dcm])
}
#[pyfunction]
pub(super) fn _vector_product<'py>(
    left: &Bound<'py, PyAny>,
    right: &Bound<'py, PyAny>,
    op: &str,
) -> PyResult<Bound<'py, PyAny>> {
    let op = op.into_pyobject(left.py())?.into_any();
    super::frame::call("_slim_ph4_product", left, &[right, &op])
}
#[pyfunction]
fn _frame_variable_map<'py>(
    this: &Bound<'py, PyAny>,
    other: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    super::frame::call("ReferenceFrame.variable_map", this, &[other])
}
#[pyfunction]
fn _frame_angular<'py>(
    this: &Bound<'py, PyAny>,
    other: &Bound<'py, PyAny>,
    op: &str,
    value: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    if op.starts_with("set") {
        let name = if op == "set_acc" {
            "ReferenceFrame.set_ang_acc"
        } else {
            "ReferenceFrame.set_ang_vel"
        };
        super::frame::call(name, this, &[other, value])
    } else {
        let name = if op == "acc" {
            "ReferenceFrame.ang_acc_in"
        } else {
            "ReferenceFrame.ang_vel_in"
        };
        super::frame::call(name, this, &[other])
    }
}
pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_vector_diff, m)?)?;
    m.add_function(wrap_pyfunction!(_vector_product, m)?)?;
    m.add_function(wrap_pyfunction!(_vector_express, m)?)?;
    m.add_function(wrap_pyfunction!(_vector_time, m)?)?;
    m.add_function(wrap_pyfunction!(_frame_variable_map, m)?)?;
    m.add_function(wrap_pyfunction!(_frame_angular, m)?)?;
    Ok(())
}
