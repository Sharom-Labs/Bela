//! Runtime view of the engine-owned Todd–Coxeter record.
use pyo3::prelude::*;
#[pyclass(name = "_CosetTableState", module = "sympy_bela._sympy_bela", weakref)]
pub(crate) struct PyCosetTable {
    pub ct: bela_native::coset::State,
}
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyCosetTable>()?;
    Ok(())
}
