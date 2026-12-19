//! Partial-velocity argument transport to the shared record operations.
use pyo3::prelude::*;

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add(
        "_vector_partial",
        crate::native::function(m.as_any(), "_adapter.ar3._vector_partial")?,
    )?;
    m.add(
        "_frame_partial",
        crate::native::function(m.as_any(), "_adapter.ar3._frame_partial")?,
    )?;
    Ok(())
}
