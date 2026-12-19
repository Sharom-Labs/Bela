//! Orientation argument transport to shared frame operations.
use pyo3::prelude::*;

#[pyfunction]
fn _frame_store_dcm(
    this: &Bound<'_, PyAny>,
    parent: &Bound<'_, PyAny>,
    dcm: &Bound<'_, PyAny>,
) -> PyResult<()> {
    super::frame::call("ReferenceFrame._dcm", this, &[parent, dcm])?;
    Ok(())
}

#[pyfunction]
fn _frame_axis(
    this: &Bound<'_, PyAny>,
    parent: &Bound<'_, PyAny>,
    axis: &Bound<'_, PyAny>,
    angle: &Bound<'_, PyAny>,
) -> PyResult<()> {
    super::frame::call("ReferenceFrame.orient_axis", this, &[parent, axis, angle])?;
    Ok(())
}

#[pyfunction]
fn _frame_orient(
    this: &Bound<'_, PyAny>,
    parent: &Bound<'_, PyAny>,
    kind: &Bound<'_, PyAny>,
    amounts: &Bound<'_, PyAny>,
    order: &Bound<'_, PyAny>,
) -> PyResult<()> {
    super::frame::call(
        "ReferenceFrame.orient",
        this,
        &[parent, kind, amounts, order],
    )?;
    Ok(())
}

#[pyfunction]
#[allow(clippy::too_many_arguments)]
fn _frame_orient_new<'py>(
    this: &Bound<'py, PyAny>,
    name: &Bound<'py, PyAny>,
    kind: &Bound<'py, PyAny>,
    amounts: &Bound<'py, PyAny>,
    order: &Bound<'py, PyAny>,
    variables: &Bound<'py, PyAny>,
    indices: &Bound<'py, PyAny>,
    latexs: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    super::frame::call(
        "ReferenceFrame.orientnew",
        this,
        &[name, kind, amounts, order, variables, indices, latexs],
    )
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_frame_orient, m)?)?;
    m.add_function(wrap_pyfunction!(_frame_orient_new, m)?)?;
    m.add_function(wrap_pyfunction!(_frame_store_dcm, m)?)?;
    m.add_function(wrap_pyfunction!(_frame_axis, m)?)?;
    Ok(())
}
