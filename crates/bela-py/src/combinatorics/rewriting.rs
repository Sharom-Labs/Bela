//! Runtime view of shared native rewriting state.
use pyo3::prelude::*;
#[pyclass(name = "_RewritingState", module = "sympy_bela._sympy_bela", weakref)]
pub(crate) struct PyRewriting {
    pub rs: bela_native::rewriting::State,
}
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyRewriting>()?;
    Ok(())
}
