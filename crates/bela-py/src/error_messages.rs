//! Lazy exception payloads: formatting happens only when Python requests it.
use pyo3::prelude::*;

#[pyclass(frozen)]
struct RelationalTruthMessage {
    relation: bela_core::Expr,
}

#[pymethods]
impl RelationalTruthMessage {
    fn __call__(&self) -> String {
        format!(
            "cannot determine truth value of Relational: {}",
            self.relation
        )
    }
}

pub(crate) fn relational_truth(relation: bela_core::Expr) -> PyErr {
    crate::host_attach(|py| -> PyResult<PyErr> {
        let callback = Py::new(py, RelationalTruthMessage { relation })?;
        let class = py
            .import("sympy_bela.core.coreerrors")?
            .getattr("LazyExceptionMessage")?;
        let message = class.call1((callback,))?;
        Ok(pyo3::exceptions::PyTypeError::new_err((message.unbind(),)))
    })
    .unwrap_or_else(|error| error)
}
