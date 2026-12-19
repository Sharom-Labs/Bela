//! Mechanical registration of the differential tower carrier and exception.
use super::de::PyDE;
use pyo3::prelude::*;
pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyDE>()?;
    m.add(
        "NonElementaryIntegralException",
        m.py()
            .get_type::<super::val::NonElementaryIntegralException>(),
    )?;
    Ok(())
}
