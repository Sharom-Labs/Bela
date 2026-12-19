//! Transport for numeric ODE solutions. The engine value answers calls,
//! attributes and its display; this class only forwards to it.
use pyo3::exceptions::PyAttributeError;
use pyo3::prelude::*;
use pyo3::types::{PyDict, PyTuple};
use bela_native::ops::numeric_solution::NUMERIC_SOLUTION;
use bela_native::payload::{self, Attempt};
use bela_native::{Ctx, NativeHost, Value};

use super::PyCodec;
use crate::native::convert::{to_native_view, to_value};

pub(super) static CODEC: PyCodec = PyCodec {
    descriptor: NUMERIC_SOLUTION.descriptor(),
    encode: |host, _, value| Ok(Py::new(host.python(), Function(value))?.into_any()),
};

/// A numeric solution of a differential equation: call it at points of
/// its `domain`; `error_estimate` estimates its largest error there.
#[pyclass(frozen, module = "sympy_bela")]
struct Function(Value);

impl Function {
    fn method<'py>(
        &self,
        py: Python<'py>,
        name: &str,
        args: &Bound<'py, PyTuple>,
        kwargs: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let args = args
            .iter()
            .map(|a| to_value(&a))
            .collect::<PyResult<Vec<_>>>()?;
        let kwargs = kwargs
            .map(|kw| {
                kw.iter()
                    .map(|(k, v)| Ok((k.extract::<String>()?, to_value(&v)?)))
                    .collect::<PyResult<Vec<_>>>()
            })
            .transpose()?
            .unwrap_or_default();
        let ctx = Ctx::new(crate::ctx(), &NativeHost);
        let result = payload::call_method(&ctx, &self.0, name, args, kwargs);
        match result {
            Some(Ok(Attempt::Handled(value))) => to_native_view(py, value),
            Some(Err(e)) => Err(crate::native::error(py, e)),
            _ => Err(PyAttributeError::new_err(name.to_owned())),
        }
    }
}

#[pymethods]
impl Function {
    #[pyo3(signature = (*args, **kwargs))]
    fn __call__<'py>(
        &self,
        py: Python<'py>,
        args: &Bound<'py, PyTuple>,
        kwargs: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        self.method(py, "__call__", args, kwargs)
    }

    #[pyo3(signature = (*args, **kwargs))]
    fn derivative<'py>(
        &self,
        py: Python<'py>,
        args: &Bound<'py, PyTuple>,
        kwargs: Option<&Bound<'py, PyDict>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        self.method(py, "derivative", args, kwargs)
    }

    fn __getattr__<'py>(&self, py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
        let ctx = Ctx::new(crate::ctx(), &NativeHost);
        match payload::get_attr(&ctx, &self.0, name) {
            Some(Ok(Attempt::Handled(value))) => to_native_view(py, value),
            Some(Err(e)) => Err(crate::native::error(py, e)),
            _ => Err(PyAttributeError::new_err(format!(
                "'Function' object has no attribute '{name}'"
            ))),
        }
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.0.py_str().map_err(|e| crate::native::error(py, e))
    }
}
