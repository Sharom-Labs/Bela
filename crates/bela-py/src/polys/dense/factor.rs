//! `sympy.polys.factortools`: the shared table's operations
//! (`bela_native::ops::polys::dense::factor`).

use pyo3::prelude::*;

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::native::add_functions(
        m,
        &[
            "dup_gf_factor",
            "dup_trial_division",
            "dmp_trial_division",
            "dup_zz_mignotte_bound",
            "dmp_zz_mignotte_bound",
            "dup_zz_hensel_step",
            "dup_zz_hensel_lift",
            "dup_zz_zassenhaus",
            "dup_zz_i_factor",
            "dmp_zz_i_factor",
            "dup_qq_i_factor",
            "dmp_qq_i_factor",
            "dup_ext_factor",
            "dmp_ext_factor",
            "dup_zz_irreducible_p",
            "dup_cyclotomic_p",
            "dup_zz_cyclotomic_poly",
            "dup_zz_cyclotomic_factor",
            "dup_zz_factor_sqf",
            "dup_zz_factor",
            "dmp_zz_wang_non_divisors",
            "dmp_zz_wang_test_points",
            "dmp_zz_wang_lead_coeffs",
            "dup_zz_diophantine",
            "dmp_zz_diophantine",
            "dmp_zz_wang_hensel_lifting",
            "dmp_zz_factor",
            "dup_factor_list",
            "dup_factor_list_include",
            "dmp_factor_list",
            "dmp_factor_list_include",
            "dup_irreducible_p",
            "dmp_irreducible_p",
            "dmp_zz_wang",
        ],
    )
}
