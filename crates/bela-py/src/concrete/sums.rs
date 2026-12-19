//! Compatibility names for the shared Sum/Product rewrite operations.
use pyo3::prelude::*;

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::native::add_functions(m, &["sum_as_product", "product_as_sum"])
}
