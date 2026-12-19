//! Transports bound variables (`e.limits`). Fields, display and equality
//! are the engine value's (`bela_native::ops::structure::bound_variable`).
use pyo3::exceptions::PyAttributeError;
use pyo3::prelude::*;
use pyo3::pyclass::CompareOp;
use bela_native::ops::structure::bound_variable::BOUND_VARIABLE;
use bela_native::payload::{self, Attempt};
use bela_native::{Ctx, NativeHost, Value};

use super::PyCodec;
use crate::native::convert::to_native_view;

pub(super) static CODEC: PyCodec = PyCodec {
    descriptor: BOUND_VARIABLE.descriptor(),
    encode: |host, _, value| Ok(Py::new(host.python(), BoundVariable(value))?.into_any()),
};

/// One limit of an integral, sum or product: `variable` and what it runs
/// `over`, exactly as given.
#[pyclass(frozen, module = "sympy_bela")]
pub(in crate::native) struct BoundVariable(pub(in crate::native) Value);

fn ctx() -> Ctx<'static> {
    Ctx::new(crate::ctx(), &NativeHost)
}

impl BoundVariable {
    fn field<'py>(&self, py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
        match payload::get_attr(&ctx(), &self.0, name) {
            Some(Ok(Attempt::Handled(value))) => to_native_view(py, value),
            Some(Err(e)) => Err(crate::native::error(py, e)),
            _ => Err(PyAttributeError::new_err(name.to_owned())),
        }
    }
}

#[pymethods]
impl BoundVariable {
    #[getter]
    fn variable<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.field(py, "variable")
    }

    #[getter]
    fn over<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.field(py, "over")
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
        let Ok(other) = other.cast_exact::<BoundVariable>() else {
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
