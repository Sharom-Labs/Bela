//! Transports pattern matches (`e.match(p)`). Lookup, iteration, display
//! and equality are the engine value's (`bela_native::ops::patterns`);
//! this class only forwards to it.
use pyo3::exceptions::{PyAttributeError, PyKeyError, PyTypeError};
use pyo3::prelude::*;
use pyo3::pyclass::CompareOp;
use pyo3::types::PyTuple;
use bela_native::ops::patterns::match_value::MATCH;
use bela_native::payload::{self, Attempt};
use bela_native::{Ctx, NativeHost, Value};

use super::PyCodec;
use crate::native::convert::{to_native_view, to_value};

pub(super) static CODEC: PyCodec = PyCodec {
    descriptor: MATCH.descriptor(),
    encode: |host, _, value| Ok(Py::new(host.python(), Match(value))?.into_any()),
};

/// A match of a pattern: a read-only mapping from pattern variable to
/// value, always true, with the matched subexpression as `node`.
#[pyclass(frozen, module = "sympy_bela", mapping)]
pub(in crate::native) struct Match(pub(in crate::native) Value);

fn ctx() -> Ctx<'static> {
    Ctx::new(crate::ctx(), &NativeHost)
}

impl Match {
    fn method<'py>(
        &self,
        py: Python<'py>,
        name: &str,
        args: Vec<Value>,
    ) -> PyResult<Bound<'py, PyAny>> {
        match payload::call_method(&ctx(), &self.0, name, args, Vec::new()) {
            Some(Ok(Attempt::Handled(value))) => to_native_view(py, value),
            Some(Err(e)) => Err(crate::native::error(py, e)),
            _ => Err(PyAttributeError::new_err(name.to_owned())),
        }
    }
}

#[pymethods]
impl Match {
    fn __bool__(&self) -> bool {
        true
    }

    fn __len__(&self) -> PyResult<usize> {
        match payload::len(&ctx(), &self.0) {
            Some(Ok(n)) => Ok(n),
            _ => Err(PyTypeError::new_err("Match has no length")),
        }
    }

    fn __getitem__<'py>(&self, key: &Bound<'py, PyAny>) -> PyResult<Bound<'py, PyAny>> {
        let py = key.py();
        match payload::item(&ctx(), &self.0, &to_value(key)?) {
            Some(Ok(value)) => to_native_view(py, value),
            Some(Err(_)) | None => Err(PyKeyError::new_err(key.clone().unbind())),
        }
    }

    fn __contains__(&self, key: &Bound<'_, PyAny>) -> PyResult<bool> {
        Ok(matches!(
            payload::item(&ctx(), &self.0, &to_value(key)?),
            Some(Ok(_))
        ))
    }

    fn __iter__<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        match payload::iter(&ctx(), &self.0) {
            Some(Ok(value)) => to_native_view(py, value)?.try_iter().map(Bound::into_any),
            Some(Err(e)) => Err(crate::native::error(py, e)),
            None => Err(PyTypeError::new_err("Match is not iterable")),
        }
    }

    fn keys<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.method(py, "keys", Vec::new())
    }

    fn values<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.method(py, "values", Vec::new())
    }

    fn items<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.method(py, "items", Vec::new())
    }

    #[pyo3(signature = (key, default=None))]
    fn get<'py>(
        &self,
        key: &Bound<'py, PyAny>,
        default: Option<&Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = key.py();
        match payload::item(&ctx(), &self.0, &to_value(key)?) {
            Some(Ok(value)) => to_native_view(py, value),
            _ => Ok(default.map_or_else(|| py.None().into_bound(py), |d| d.clone())),
        }
    }

    /// The matched subexpression.
    #[getter]
    fn node<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        match payload::get_attr(&ctx(), &self.0, "node") {
            Some(Ok(Attempt::Handled(value))) => to_native_view(py, value),
            Some(Err(e)) => Err(crate::native::error(py, e)),
            _ => Err(PyAttributeError::new_err("node")),
        }
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.0.py_str().map_err(|e| crate::native::error(py, e))
    }

    fn __hash__(&self, py: Python<'_>) -> PyResult<isize> {
        match payload::hash(&ctx(), &self.0) {
            Some(Ok(h)) => Ok(h as isize),
            Some(Err(e)) => Err(crate::native::error(py, e)),
            None => Ok(0),
        }
    }

    fn __richcmp__<'py>(
        &self,
        other: &Bound<'py, PyAny>,
        op: CompareOp,
    ) -> PyResult<Bound<'py, PyAny>> {
        let py = other.py();
        let Ok(other) = other.cast_exact::<Match>() else {
            return Ok(py.NotImplemented().into_bound(py));
        };
        let op = match op {
            CompareOp::Eq => payload::CompareOp::Eq,
            CompareOp::Ne => payload::CompareOp::Ne,
            _ => return Ok(py.NotImplemented().into_bound(py)),
        };
        match payload::compare(&ctx(), &self.0, &other.get().0, op) {
            Some(Ok(Attempt::Handled(value))) => to_native_view(py, value),
            Some(Err(e)) => Err(crate::native::error(py, e)),
            _ => Ok(py.NotImplemented().into_bound(py)),
        }
    }
}

/// Register `Match` as a read-only mapping.
pub(in crate::native) fn register(py: Python<'_>) -> PyResult<()> {
    let mapping = py.import("collections.abc")?.getattr("Mapping")?;
    mapping.call_method1("register", PyTuple::new(py, [py.get_type::<Match>()])?)?;
    Ok(())
}
