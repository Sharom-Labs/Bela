//! The only remaining callable is a primitive printer-result codec. All
//! differential-geometry algorithms and callback policy are native.
use pyo3::prelude::*;

#[pyclass]
struct StringPrinter {
    callback: Py<PyAny>,
}
#[pymethods]
impl StringPrinter {
    fn __call__(&self, value: &Bound<'_, PyAny>) -> PyResult<String> {
        self.callback.bind(value.py()).call1((value,))?.extract()
    }
}
#[pyfunction]
fn _dg_str(py: Python<'_>, e: &Bound<'_, PyAny>, print: Py<PyAny>) -> PyResult<Option<String>> {
    let e = crate::native::to_value(e)?;
    let callback = Bound::new(py, StringPrinter { callback: print })?.into_any();
    let callback = crate::native::convert::retained_value(&callback);
    let result = crate::native::with_ctx(py, |c| {
        bela_native::ops::slim_lv1_diffgeom::text_value(c, &e, &callback)
    })?;
    crate::native::value_to_py(py, result, None)?.extract()
}
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_dg_str, m)?)?;
    Ok(())
}
