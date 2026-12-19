//! Python ownership and method binding for the shared regime value.
use pyo3::prelude::*;
use bela_native::{Value, find, ops::asymptotic_relations::RELATION};

use super::{codecs::PyCodec, polynomial::PolynomialMethod};

pub(super) static CODEC: PyCodec = PyCodec {
    descriptor: RELATION.descriptor(),
    encode: |host, _, value| Ok(Py::new(host.python(), AsymptoticRelation(value))?.into_any()),
};

#[pyclass(frozen, module = "sympy_bela")]
pub(super) struct AsymptoticRelation(pub(super) Value);

#[pymethods]
impl AsymptoticRelation {
    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        self.0.py_repr().map_err(|e| super::error(py, e))
    }

    fn __bool__(&self, py: Python<'_>) -> PyResult<bool> {
        let ctx = bela_native::Ctx::new(crate::ctx(), &bela_native::NativeHost);
        ctx.truthy(&self.0).map_err(|e| super::error(py, e))
    }
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    let op = find("AsymptoticRelation.in_limit").expect("asymptotic relation operation");
    py.get_type::<AsymptoticRelation>()
        .setattr("in_limit", Bound::new(py, PolynomialMethod::unbound(op))?)?;
    m.add_class::<AsymptoticRelation>()
}
