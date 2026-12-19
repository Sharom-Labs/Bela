//! Python metadata view of an engine-owned homomorphism record.
use pyo3::prelude::*;

#[pyclass(name = "_HomState", module = "sympy_bela._sympy_bela")]
pub(crate) struct PyHom {
    pub state: bela_native::ops::slim_cb1_hom::Handle,
}
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyHom>()?;
    Ok(())
}
