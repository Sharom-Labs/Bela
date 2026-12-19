//! Utilities use the shared operation table. Keep the module/register shape
//! until the serial UZ cleanup; no iterable algorithms remain in PyO3.

use pyo3::prelude::*;

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("gt", m.py().import("operator")?.getattr("gt")?)?;
    Ok(())
}
