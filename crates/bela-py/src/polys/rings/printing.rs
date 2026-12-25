//! Binding transport for the shared sparse formatters.
use bela_native::ops::slim_po3_printing as kernel;
use bela_polys::rings::{SPoly, big::BigPoly};
use pyo3::prelude::*;

pub fn poly_str(py: Python<'_>, p: &SPoly) -> PyResult<String> {
    crate::native::with_ctx(py, |c| kernel::small(c, p))
}
pub fn wide_poly_str(py: Python<'_>, p: &BigPoly) -> PyResult<String> {
    crate::native::with_ctx(py, |c| kernel::wide(c, p))
}
