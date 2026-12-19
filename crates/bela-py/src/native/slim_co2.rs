//! CO2 value transport. Public Python classes and their descriptors stay put.
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};

/// Retained adapters keep their original CPython signatures and allocation.
pub(crate) fn operation<'py>(
    py: Python<'py>,
    name: &str,
    values: impl IntoIterator<Item = Bound<'py, PyAny>>,
    keywords: Option<&Bound<'py, PyDict>>,
) -> PyResult<Bound<'py, PyAny>> {
    super::call(
        py,
        name,
        &PyTuple::new(py, values.into_iter().collect::<Vec<_>>())?,
        keywords,
    )
    .map(|value| value.into_bound(py))
}
