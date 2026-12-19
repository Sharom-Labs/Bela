//! Python transport of the shared Operator payload.
use pyo3::prelude::*;
use bela_native::{Value, find, ops::native_operator::OPERATOR};

use super::{codecs::PyCodec, polynomial::PolynomialMethod};

pub(super) static CODEC: PyCodec = PyCodec {
    descriptor: OPERATOR.descriptor(),
    encode: |host, _, value| Ok(Py::new(host.python(), Operator(value))?.into_any()),
};

#[pyclass(frozen, module = "sympy_bela")]
pub(super) struct Operator(pub(super) Value);

#[pymethods]
impl Operator {
    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.0.py_repr().map_err(|e| super::error(py, e))
    }
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    let cls = py.get_type::<Operator>();
    for (name, operation, property) in [
        ("from_formula", "native.Operator.from_formula", false),
        ("__call__", "native.Operator.__call__", false),
        ("__mul__", "native.Operator.__mul__", false),
        ("is_linear", "native.Operator.is_linear", true),
        ("adjoint", "native.Operator.adjoint", false),
        ("is_self_adjoint", "native.Operator.is_self_adjoint", false),
        ("eigenvalue", "native.Operator.eigenvalue", false),
        ("eigenvalues", "native.Operator.eigenvalues", false),
    ] {
        let op = find(operation).expect("shared Operator operation");
        let descriptor = if property {
            PolynomialMethod::attribute(op)
        } else {
            PolynomialMethod::unbound(op)
        };
        cls.setattr(name, Bound::new(py, descriptor)?)?;
    }
    m.add_class::<Operator>()
}
