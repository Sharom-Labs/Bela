//! Sparse rational-function fields; constructors use the shared table.

mod element;
mod field;
mod ops;

pub use element::PyFracElement;
pub(crate) use element::{owned_fraction, remember_fraction};
pub use field::{PyFracField, field_obj};
use pyo3::prelude::*;

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyFracField>()?;
    m.add_class::<PyFracElement>()?;
    crate::native::add_functions(m, &["field", "xfield", "vfield", "sfield"])?;
    Ok(())
}
