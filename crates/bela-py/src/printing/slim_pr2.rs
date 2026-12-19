//! Mechanical table-call adapter for printer methods that already extracted arguments.
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};

pub(crate) fn call<'py>(
    py: Python<'py>,
    name: &str,
    args: Vec<Py<PyAny>>,
    kwargs: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    crate::native::call(py, name, &PyTuple::new(py, args)?, kwargs)
        .map(|value| value.into_bound(py))
}
