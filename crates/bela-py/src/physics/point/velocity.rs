//! Point velocity argument transport to the shared kinematics owner.
use pyo3::prelude::*;

#[pyfunction]
fn _point_velocity<'py>(
    this: &Bound<'py, PyAny>,
    frame: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    super::call("Point.vel", this, &[frame])
}

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(_point_velocity, m)?)?;
    Ok(())
}
