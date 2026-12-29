//! What counts as an iterable and as a sequence, as SymPy's `iterable` and
//! `is_sequence` decide it. Every check of the bindings goes through here.
//!
//! Python iterates over an object with `__iter__`, and also over one that has
//! only `__getitem__` (by index, until an `IndexError`). Asking for an
//! `__iter__` attribute misses the second kind.

use pyo3::intern;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::{PyDict, PyList, PyString, PyTuple, PyType};

use crate::attr::{getattr_opt, hasattr};

/// Whether `iter(x)` works and `x` is not text, a `dict`, or `NotIterable`.
/// An `_iterable` attribute decides when there is one.
#[pyfunction]
#[pyo3(name = "_iterable")]
pub(crate) fn iterable(x: &Bound<'_, PyAny>) -> PyResult<bool> {
    let py = x.py();
    if x.is_exact_instance_of::<PyList>() || x.is_exact_instance_of::<PyTuple>() {
        return Ok(true);
    }
    if let Some(flag) = getattr_opt(x, intern!(py, "_iterable"))? {
        return flag.is_truthy();
    }
    if x.is_instance_of::<PyString>() || x.is_instance_of::<PyDict>() {
        return Ok(false);
    }
    match x.try_iter() {
        Ok(_) => {}
        Err(e) if e.is_instance_of::<pyo3::exceptions::PyTypeError>(py) => return Ok(false),
        Err(e) => return Err(e),
    }
    static EXCLUDED: PyOnceLock<Py<PyType>> = PyOnceLock::new();
    Ok(!x.is_instance(EXCLUDED.import(py, "sympy_bela.utilities.iterables", "NotIterable")?)?)
}

/// Whether `x` is indexable and [`iterable`].
#[pyfunction]
#[pyo3(name = "_is_sequence")]
pub(crate) fn is_sequence(x: &Bound<'_, PyAny>) -> PyResult<bool> {
    let name = intern!(x.py(), "__getitem__");
    // Special methods live on the class; asking an expression itself would
    // run a user class's `__getattr__`.
    let indexed = if x.is_instance_of::<crate::PyExpr>() {
        hasattr(x.get_type().as_any(), name)?
    } else {
        hasattr(x, name)?
    };
    Ok(indexed && iterable(x)?)
}
