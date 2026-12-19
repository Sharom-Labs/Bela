//! Attribute lookups that may miss, without raising.
//!
//! Under the limited API before 3.13, PyO3's `getattr_opt` and `hasattr`
//! fall back to `PyObject_GetAttr` and clear the `AttributeError`, which
//! formats an error message on every miss (about 0.4us). The builtin
//! `getattr(obj, name, default)` looks up without raising for objects
//! using the generic attribute lookup, as CPython's own optional lookup
//! does, with the same results.

/// An explicit opt-in, never arbitrary truthiness of a user marker.
pub(crate) fn pure_marked(value: &Bound<'_, PyAny>) -> bool {
    let marker = if value.is_instance_of::<pyo3::types::PyType>() {
        value
            .getattr("__dict__")
            .and_then(|d| d.call_method1("get", (bela_core::pure::MARKER,)))
    } else {
        value.getattr(bela_core::pure::MARKER)
    };
    marker.is_ok_and(|v| {
        v.is_instance_of::<pyo3::types::PyBool>() && v.extract::<bool>().unwrap_or(false)
    })
}

use pyo3::BoundObject;
use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::PyString;

/// `builtins.getattr` and the default it returns on a miss.
fn getattr_and_missing(py: Python<'_>) -> PyResult<&(Py<PyAny>, Py<PyAny>)> {
    static GETATTR: PyOnceLock<(Py<PyAny>, Py<PyAny>)> = PyOnceLock::new();
    GETATTR.get_or_try_init(py, || {
        let builtins = py.import("builtins")?;
        Ok((
            builtins.getattr("getattr")?.unbind(),
            builtins.getattr("object")?.call0()?.unbind(),
        ))
    })
}

/// `obj.name`, or None when `obj` has no such attribute.
pub(crate) fn getattr_opt<'py>(
    obj: &Bound<'py, PyAny>,
    name: &Bound<'py, PyString>,
) -> PyResult<Option<Bound<'py, PyAny>>> {
    let py = obj.py();
    let (getattr, missing) = getattr_and_missing(py)?;
    let v = getattr.bind(py).call1((obj, name, missing.bind(py)))?;
    Ok((!v.is(missing.bind(py))).then_some(v))
}

/// `hasattr(obj, name)`.
pub(crate) fn hasattr(obj: &Bound<'_, PyAny>, name: &Bound<'_, PyString>) -> PyResult<bool> {
    getattr_opt(obj, name).map(|v| v.is_some())
}

/// [`getattr_opt`] and [`hasattr`] as methods, taking any name PyO3's own
/// `getattr_opt`/`hasattr` take (a `&str`, an interned string).
pub(crate) trait AttrExt<'py> {
    /// `self.name`, or None when there is no such attribute.
    fn get_attr_opt<N>(&self, name: N) -> PyResult<Option<Bound<'py, PyAny>>>
    where
        N: IntoPyObject<'py, Target = PyString>,
        N::Error: Into<PyErr>;

    /// `hasattr(self, name)`.
    fn has_attr<N>(&self, name: N) -> PyResult<bool>
    where
        N: IntoPyObject<'py, Target = PyString>,
        N::Error: Into<PyErr>,
    {
        self.get_attr_opt(name).map(|v| v.is_some())
    }
}

impl<'py, T> AttrExt<'py> for Bound<'py, T> {
    fn get_attr_opt<N>(&self, name: N) -> PyResult<Option<Bound<'py, PyAny>>>
    where
        N: IntoPyObject<'py, Target = PyString>,
        N::Error: Into<PyErr>,
    {
        let name = name.into_pyobject(self.py()).map_err(Into::into)?;
        getattr_opt(self.as_any(), &name.as_borrowed())
    }
}
