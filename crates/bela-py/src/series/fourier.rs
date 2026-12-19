//! Series binding registration; policy is shared in native-calculus.
use pyo3::prelude::*;

pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::native::add_functions(
        m,
        &[
            "finite_fourier_series_new",
            "fourier_interval",
            "fourier_length",
            "fourier_term",
            "fourier_getitem",
            "fourier_add",
        ],
    )
}
