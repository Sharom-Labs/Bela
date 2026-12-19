//! AlgebraicNumber compatibility bindings; source slots remain authoritative.
use pyo3::prelude::*;

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::native::add_functions(
        m,
        &[
            "_an_to_root",
            "_an_new",
            "_an_minpoly",
            "_an_rep",
            "_an_native_coeffs",
            "_an_coeffs",
            "_an_as_poly",
            "_an_as_expr",
            "_an_is_primitive",
            "_an_field_element",
            "_an_to_algebraic_integer",
            "_an_minpoly_of_element",
        ],
    )
}
