//! Mechanical Python transport for the native set carrier.
use pyo3::{prelude::*, types::PyType};
use bela_native::{Value, ops::native_sets::NATIVE_SET};

use super::PyCodec;

pub(super) static CODEC: PyCodec = PyCodec {
    descriptor: NATIVE_SET.descriptor(),
    encode: |host, _, value| Ok(Py::new(host.python(), MathSet(value))?.into_any()),
};

/// An immutable mathematical set. The `Math` prefix distinguishes it from
/// `typing.Set` and `collections.abc.Set`.
#[pyclass(frozen, module = "sympy_bela")]
pub(in crate::native) struct MathSet(pub(in crate::native) Value);

pub(crate) fn expression(value: &Bound<'_, PyAny>) -> Option<bela_core::Expr> {
    value.cast_exact::<MathSet>().ok()?.get().0.to_expr()
}

pub(in crate::native) fn class(py: Python<'_>) -> Bound<'_, PyType> {
    py.get_type::<MathSet>()
}

#[pymethods]
impl MathSet {
    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.0.py_str().map_err(|err| crate::native::error(py, err))
    }
}
