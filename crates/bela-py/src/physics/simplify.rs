//! Typed internal simplify-hook transport; policy lives in the native table.
use pyo3::prelude::*;
use pyo3::types::PyTuple;
pub(crate) fn _units_simplify<'py>(
    expr: &Bound<'py, PyAny>,
    across: &Bound<'py, PyAny>,
    system: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let py = expr.py();
    let args = PyTuple::new(py, [expr, across, system])?;
    crate::native::call(py, "_units_simplify", &args, None).map(|v| v.into_bound(py))
}
