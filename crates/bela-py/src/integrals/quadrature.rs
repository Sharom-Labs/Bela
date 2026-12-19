//! Module wiring: argument policies and quadrature kernels are shared.
use pyo3::prelude::*;
pub(super) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::native::add_functions(
        m,
        &[
            "gauss_legendre",
            "gauss_laguerre",
            "gauss_hermite",
            "gauss_chebyshev_t",
            "gauss_chebyshev_u",
            "gauss_gen_laguerre",
            "gauss_jacobi",
            "gauss_lobatto",
        ],
    )
}
