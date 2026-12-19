//! A Python iterator view over the shared native PowerSet state machine.
use pyo3::prelude::*;
use std::sync::{Arc, Mutex};
use bela_native::{NativeIter, Value};

// Keep the old iterator protocol rather than a Python generator: custom
// element iterators may resume after an exception or StopIteration.
#[pyclass(name = "PowerSetIter", module = "sympy_bela._sympy_bela", unsendable)]
pub(crate) struct PyPowerSetIter {
    inner: Arc<Mutex<NativeIter>>,
}
#[pymethods]
impl PyPowerSetIter {
    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }
    fn __next__(&mut self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        let host = crate::native::PyHost::new(py);
        let result = bela_native::with_iter_host(
            &host,
            &mut *self.inner.lock().expect("PowerSet iterator"),
        );
        crate::take_callback_error()?;
        result
            .map_err(|e| crate::native::error(py, e))?
            .map(|v| crate::native::convert::to_py(py, v, None).map(Bound::unbind))
            .transpose()
    }
}
#[pyfunction]
fn _power_set_iter(elements: Bound<'_, PyAny>) -> PyPowerSetIter {
    let Value::Iter(inner) = bela_native::ops::slim_sv1_sets::power_set_iter(
        crate::native::convert::retained_value(&elements),
    ) else {
        unreachable!("PowerSet iterator kernel")
    };
    PyPowerSetIter { inner }
}
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyPowerSetIter>()?;
    m.add_function(wrap_pyfunction!(_power_set_iter, m)?)?;
    Ok(())
}
