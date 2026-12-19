//! `sympy.core.sorting`: `default_sort_key` and `ordered`.
//!
//! Keys are immutable Python tuples materialized from the engine's cached
//! keys. Containers and strings get SymPy's keys, and a class with its
//! own `sort_key` method is asked for its key.

mod key;

use pyo3::basic::CompareOp;
use pyo3::prelude::*;
use pyo3::types::PyTuple;
use bela_core::order::Key;
use bela_core::order::SortKeys;

use crate::PyExpr;

/// A `default_sort_key` value: compares like SymPy's sort keys.
#[pyclass(frozen, name = "_SortKey", module = "sympy_bela.core.sorting")]
pub(crate) struct SortKey {
    /// The expression.
    #[pyo3(get)]
    e: Py<PyAny>,
    key: Key,
}

#[pymethods]
impl SortKey {
    #[new]
    fn new(e: &Bound<'_, PyAny>) -> PyResult<Self> {
        let inner = e.cast::<PyExpr>()?.get().inner.clone();
        // SymPy computes the key eagerly, even if it is never compared.
        let key = SortKeys.key(&inner);
        crate::take_callback_error()?;
        Ok(SortKey {
            e: e.clone().unbind(),
            key,
        })
    }

    fn __richcmp__(&self, other: &Bound<'_, PyAny>, op: CompareOp) -> PyResult<Py<PyAny>> {
        let py = other.py();
        let mine = key::materialize(py, &self.key)?;
        let theirs = if let Ok(other) = other.cast::<SortKey>() {
            key::materialize(py, &other.get().key)?
        } else {
            other.clone()
        };
        Ok(mine.rich_compare(&theirs, op)?.unbind())
    }

    fn __hash__(&self, py: Python<'_>) -> PyResult<isize> {
        key::materialize(py, &self.key)?.hash()
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        Ok(format!("_SortKey({})", self.e.bind(py).repr()?))
    }
}

#[pyfunction]
#[pyo3(signature = (seq, keys=None, default=true, warn=false))]
pub(crate) fn ordered<'py>(
    seq: &Bound<'py, PyAny>,
    keys: Option<&Bound<'py, PyAny>>,
    default: bool,
    warn: bool,
) -> PyResult<Bound<'py, PyAny>> {
    let py = seq.py();
    let keys = keys.cloned().unwrap_or_else(|| py.None().into_bound(py));
    let args = PyTuple::new(
        py,
        [
            seq.clone(),
            keys,
            default.into_pyobject(py)?.to_owned().into_any(),
            warn.into_pyobject(py)?.to_owned().into_any(),
        ],
    )?;
    crate::native::call(py, "ordered", &args, None).map(|value| value.into_bound(py))
}

#[pyfunction]
#[pyo3(name = "_nodes")]
pub(crate) fn nodes<'py>(e: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
    let py = e.py();
    crate::native::call(py, "_nodes", &PyTuple::new(py, [e.clone()])?, None)
        .map(|value| value.into_bound(py))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<SortKey>()?;
    m.add_function(wrap_pyfunction!(key::_expr_sort_key, m)?)?;
    m.add_function(wrap_pyfunction!(nodes, m)?)?;
    crate::native::add_functions(m, &["default_sort_key"])?;
    m.add_function(wrap_pyfunction!(ordered, m)?)?;
    Ok(())
}
