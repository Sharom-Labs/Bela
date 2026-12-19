//! Mechanical Python class handles for the engine's literal-array codec.
//! Tensor construction, methods, manager state and deprecated data are shared
//! operations in bela-native-discrete, not Python implementations.
use pyo3::prelude::*;
use pyo3::types::PyType;

fn class_handle(cls: &Bound<'_, PyType>) -> PyResult<bela_core::opaque::OpaqueClass> {
    crate::combinatorics::handle(cls)
}
#[pyfunction]
fn _tens_init(array: &Bound<'_, PyType>, dict: &Bound<'_, PyType>) -> PyResult<()> {
    bela_tensor::tens::arrays::set_array_class(class_handle(array)?);
    bela_tensor::tens::element::set_dict_class(class_handle(dict)?);
    Ok(())
}
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_tens_init, m)?)?;
    Ok(())
}
