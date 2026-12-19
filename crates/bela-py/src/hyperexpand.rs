//! Hyperexpand's record codecs and orchestration live in slim_ca1_hyperexpand.
//! Retain the extension submodule for the Python class/view module.
use pyo3::prelude::*;

pub(crate) fn register(simplify: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::submodule::add(simplify, "simplify.hyperexpand", |m| {
        crate::native::add_functions(m, &["hyperexpand"])?;
        Ok(())
    })?;
    Ok(())
}
