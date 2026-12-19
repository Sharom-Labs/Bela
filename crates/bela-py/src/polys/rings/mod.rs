//! Sparse polynomial rings and elements; constructors use the shared table.

mod compat;
mod element;
mod printing;
mod ring;
mod value;

pub use element::PyPolyElement;
pub(crate) use element::{owned_element, remember_element};
use pyo3::prelude::*;
pub use ring::{PyPolyRing, parse_symbols, ring_obj};

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyPolyRing>()?;
    m.add_class::<PyPolyElement>()?;
    crate::native::add_functions(m, &["ring", "xring", "vring", "sring"])?;
    Ok(())
}
