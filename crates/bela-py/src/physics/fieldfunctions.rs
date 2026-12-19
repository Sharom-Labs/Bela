//! Field-calculus argument codecs for the shared operations.
use pyo3::prelude::*;
#[pyfunction]
fn _physics_field<'py>(
    field: &Bound<'py, PyAny>,
    frame: &Bound<'py, PyAny>,
    op: &str,
) -> PyResult<Bound<'py, PyAny>> {
    super::frame::call(&format!("physics.vector.{op}"), field, &[frame])
}
#[pyfunction]
fn _physics_field_test<'py>(
    field: &Bound<'py, PyAny>,
    conservative: bool,
) -> PyResult<Bound<'py, PyAny>> {
    super::frame::call(
        if conservative {
            "physics.vector.is_conservative"
        } else {
            "physics.vector.is_solenoidal"
        },
        field,
        &[],
    )
}
#[pyfunction]
fn _physics_potential<'py>(
    field: &Bound<'py, PyAny>,
    frame: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    super::frame::call("physics.vector.scalar_potential", field, &[frame])
}
#[pyfunction]
fn _physics_potential_difference<'py>(
    field: &Bound<'py, PyAny>,
    frame: &Bound<'py, PyAny>,
    point1: &Bound<'py, PyAny>,
    point2: &Bound<'py, PyAny>,
    origin: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    super::frame::call(
        "physics.vector.scalar_potential_difference",
        field,
        &[frame, point1, point2, origin],
    )
}
pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_physics_field, m)?)?;
    m.add_function(wrap_pyfunction!(_physics_field_test, m)?)?;
    m.add_function(wrap_pyfunction!(_physics_potential, m)?)?;
    m.add_function(wrap_pyfunction!(_physics_potential_difference, m)?)?;
    Ok(())
}
