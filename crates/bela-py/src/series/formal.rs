//! Series binding registration; policy is shared in native-calculus.
use pyo3::prelude::*;

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::native::add_functions(
        m,
        &[
            "fps_term",
            "fps_getitem",
            "fps_infinite",
            "fps_pow_x",
            "fps_binop",
            "fps_neg",
            "fps_finite_terms",
            "fps_finite_function",
        ],
    )
}
