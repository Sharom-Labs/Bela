//! Shared special polynomial operations; Python's random state remains a host service.

use pyo3::prelude::*;

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::native::add_functions(
        m,
        &[
            "f_polys",
            "w_polys",
            "dmp_fateman_poly_F_1",
            "dmp_fateman_poly_F_2",
            "dmp_fateman_poly_F_3",
            "fateman_poly_F_1",
            "fateman_poly_F_2",
            "fateman_poly_F_3",
            "dup_jacobi",
            "dup_gegenbauer",
            "dup_chebyshevt",
            "dup_chebyshevu",
            "dup_hermite",
            "dup_hermite_prob",
            "dup_legendre",
            "dup_laguerre",
            "dup_spherical_bessel_fn",
            "dup_spherical_bessel_fn_minus",
            "dup_bernoulli",
            "dup_bernoulli_c",
            "dup_genocchi",
            "dup_euler",
            "dup_andre",
            "jacobi_poly",
            "gegenbauer_poly",
            "chebyshevt_poly",
            "chebyshevu_poly",
            "hermite_poly",
            "hermite_prob_poly",
            "legendre_poly",
            "laguerre_poly",
            "spherical_bessel_fn",
            "bernoulli_poly",
            "bernoulli_c_poly",
            "genocchi_poly",
            "euler_poly",
            "andre_poly",
            "cyclotomic_poly",
            "swinnerton_dyer_poly",
            "symmetric_poly",
            "interpolating_poly",
            "random_poly",
        ],
    )?;
    Ok(())
}
