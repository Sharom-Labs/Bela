//! Polynomial-matrix normal forms and LLL: shared table bindings.
use pyo3::prelude::*;

pub fn register_normalforms(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::native::add_functions(
        m,
        &[
            "add_columns",
            "_hermite_normal_form",
            "_hermite_normal_form_modulo_D",
        ],
    )
}

pub fn register_lll(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::native::add_functions(m, &["_ddm_lll"])
}
