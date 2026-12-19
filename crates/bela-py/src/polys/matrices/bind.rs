//! `NativeMethod`: a native function of the matrix modules as a method of
//! the Python shells `DDM`, `SDM` and `DomainMatrix`, the instance being
//! its first argument. A `functools.partialmethod` did this at ~10 times
//! the cost of a Python method per call.

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::types::PyType;

#[pyclass(frozen, module = "sympy_bela._sympy_bela.polys.matrices")]
pub struct NativeMethod {
    func: Py<PyAny>,
}

fn method_type(py: Python<'_>) -> PyResult<&Bound<'_, PyType>> {
    static METHOD: PyOnceLock<Py<PyType>> = PyOnceLock::new();
    METHOD.import(py, "types", "MethodType")
}

#[pymethods]
impl NativeMethod {
    #[new]
    pub(crate) fn new(func: Py<PyAny>) -> Self {
        NativeMethod { func }
    }

    /// The function itself from the class, a bound method from an instance.
    fn __get__<'py>(
        &self,
        py: Python<'py>,
        obj: Option<Bound<'py, PyAny>>,
        _owner: Option<Bound<'py, PyAny>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        match obj {
            Some(o) if !o.is_none() => method_type(py)?.call1((self.func.bind(py), o)),
            _ => Ok(self.func.bind(py).clone()),
        }
    }

    /// The function, as `partialmethod.func`.
    #[getter]
    fn func(&self, py: Python<'_>) -> Py<PyAny> {
        self.func.clone_ref(py)
    }
}
