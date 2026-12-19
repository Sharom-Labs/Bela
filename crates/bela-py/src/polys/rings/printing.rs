//! Binding transport for the shared sparse formatters.
use pyo3::prelude::*;
use bela_native::ops::slim_po3_printing as kernel;
use bela_polys::rings::{SPoly, big::BigPoly};

pub fn poly_str(py: Python<'_>, p: &SPoly) -> PyResult<String> {
    crate::native::with_ctx(py, |c| kernel::small(c, p))
}
pub fn wide_poly_str(py: Python<'_>, p: &BigPoly) -> PyResult<String> {
    crate::native::with_ctx(py, |c| kernel::wide(c, p))
}
