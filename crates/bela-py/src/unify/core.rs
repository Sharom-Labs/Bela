//! Only the Python term classes remain: their protocol dunders are codecs.
use pyo3::prelude::*;

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    super::terms::register(m)?;
    Ok(())
}
