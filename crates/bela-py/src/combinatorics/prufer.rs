//! Runtime view of engine-owned Prufer state. No combinatorics lives here.
use pyo3::prelude::*;
use pyo3::types::PyList;
use bela_native::ops::slim_cb1_prufer as native;

#[pyclass(name = "_PruferState", module = "sympy_bela._sympy_bela")]
pub(crate) struct PruferState {
    pub state: native::Handle,
}
impl PruferState {
    fn query<'py>(&self, py: Python<'py>, name: &str) -> PyResult<Bound<'py, PyAny>> {
        let value = crate::native::with_ctx(py, |c| native::query(c, &self.state, name))?;
        crate::native::value_to_py(py, value, None)
    }
}
#[pymethods]
impl PruferState {
    #[new]
    fn new(items: &Bound<'_, PyAny>) -> PyResult<Self> {
        let values = crate::native::to_value(items)?;
        let state = crate::native::with_ctx(items.py(), |c| native::new(c, &values))?;
        Ok(Self { state })
    }
    fn prufer_repr<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        self.query(py, "prufer_repr")?
            .cast_into()
            .map_err(Into::into)
    }
    fn tree_repr<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        self.query(py, "tree_repr")?.cast_into().map_err(Into::into)
    }
    #[getter]
    fn nodes<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.query(py, "nodes")
    }
    fn rank<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.query(py, "rank")
    }
    fn size<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        self.query(py, "size")
    }
}
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PruferState>()?;
    Ok(())
}
