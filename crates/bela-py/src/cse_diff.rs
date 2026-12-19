//! Forward-CSE Jacobian operations are installed on the Python side from
//! the shared table. Keep this extension submodule for import compatibility.
use pyo3::prelude::*;

#[allow(unused_variables)]
pub(crate) fn register(simplify: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::submodule::add(simplify, "simplify._cse_diff", |m| Ok(()))?;
    Ok(())
}
