//! Vector type checks and legacy point-inertia argument transport.
use pyo3::prelude::*;

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add(
        "_mech_point_inertia",
        crate::native::function(m.as_any(), "_adapter.ar3._mech_point_inertia")?,
    )?;
    Ok(())
}
