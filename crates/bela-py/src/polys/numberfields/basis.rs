//! Integral-basis functions use the shared native operation table.
use pyo3::prelude::*;
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::native::add_functions(m, &["round_two", "nilradical_mod_p"])
}
