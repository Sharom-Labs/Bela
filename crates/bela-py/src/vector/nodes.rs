//! Primitive value views for the shared vector constructor kernels.
use super::PyR;
use pyo3::prelude::*;
use pyo3::types::PyTuple;
use bela_native::ops::slim_vc1_vector_nodes as kernel;

#[pyfunction]
#[pyo3(signature = (class, *args))]
fn _vec_new<'py>(py: Python<'py>, class: &str, args: &Bound<'py, PyTuple>) -> PyR<'py> {
    let args: Vec<_> = args
        .iter()
        .map(|value| crate::native::convert::retained_value(&value))
        .collect();
    let value = crate::native::with_ctx(py, |c| kernel::construct(c, class, &args))?;
    crate::native::value_to_py(py, value, None)
}
#[pyfunction]
#[allow(clippy::too_many_arguments)]
fn _vec_coordsys<'py>(
    py: Python<'py>,
    name: &Bound<'py, PyAny>,
    transformation: &Bound<'py, PyAny>,
    parent: &Bound<'py, PyAny>,
    location: &Bound<'py, PyAny>,
    rotation_matrix: &Bound<'py, PyAny>,
    vector_names: &Bound<'py, PyAny>,
    variable_names: &Bound<'py, PyAny>,
) -> PyR<'py> {
    let raw = crate::native::convert::retained_value;
    let value = crate::native::with_ctx(py, |c| {
        kernel::coordsys(
            c,
            &raw(name),
            &raw(transformation),
            &raw(parent),
            &raw(location),
            &raw(rotation_matrix),
            &raw(vector_names),
            &raw(variable_names),
            &crate::geometry::Codec(py),
        )
    })?;
    crate::native::value_to_py(py, value, None)
}
#[pyfunction]
fn _vec_point<'py>(
    py: Python<'py>,
    name: &Bound<'py, PyAny>,
    position: &Bound<'py, PyAny>,
    parent: &Bound<'py, PyAny>,
) -> PyR<'py> {
    let raw = crate::native::convert::retained_value;
    let value = crate::native::with_ctx(py, |c| {
        kernel::point(
            c,
            &raw(name),
            &raw(position),
            &raw(parent),
            &crate::geometry::Codec(py),
        )
    })?;
    crate::native::value_to_py(py, value, None)
}
pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_vec_new, m)?)?;
    m.add_function(wrap_pyfunction!(_vec_coordsys, m)?)?;
    m.add_function(wrap_pyfunction!(_vec_point, m)?)?;
    Ok(())
}
