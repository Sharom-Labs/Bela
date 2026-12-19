//! Frame graph argument transport to shared operations.
use pyo3::prelude::*;

#[pyfunction]
fn _frame_path<'py>(
    this: &Bound<'py, PyAny>,
    other: &Bound<'py, PyAny>,
    num: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    super::frame::call("ReferenceFrame._dict_list", this, &[other, num])
}

#[pyfunction]
fn _frame_dcm<'py>(
    this: &Bound<'py, PyAny>,
    other: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    super::frame::call("ReferenceFrame.dcm", this, &[other])
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_frame_path, m)?)?;
    m.add_function(wrap_pyfunction!(_frame_dcm, m)?)?;
    Ok(())
}
