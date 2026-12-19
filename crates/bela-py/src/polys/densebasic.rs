//! `sympy.polys.densebasic`: the shared table's operations
//! (`bela_native::ops::polys::dense::basic`).

use pyo3::prelude::*;

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::native::add_functions(
        m,
        &[
            "dup_LC",
            "dup_TC",
            "poly_LC",
            "poly_TC",
            "dmp_ground_LC",
            "dmp_ground_TC",
            "dmp_true_LT",
            "dup_degree",
            "dmp_degree",
            "dmp_degree_in",
            "dmp_degree_list",
            "dup_nth",
            "dmp_nth",
            "dmp_ground_nth",
            "dmp_list_terms",
            "dmp_validate",
            "dmp_zero_p",
            "dmp_strip",
            "dup_reverse",
            "dup_to_tuple",
            "dmp_to_tuple",
            "dmp_zero",
            "dmp_ground_p",
            "dmp_one_p",
            "dmp_ground",
            "dmp_one",
            "dmp_zeros",
            "dmp_grounds",
            "dmp_negative_p",
            "dmp_positive_p",
            "dmp_nest",
            "dmp_raise",
            "dup_deflate",
            "dmp_deflate",
            "dup_multi_deflate",
            "dmp_multi_deflate",
            "dup_inflate",
            "dmp_inflate",
            "dup_terms_gcd",
            "dmp_terms_gcd",
            "dup_slice",
            "dmp_slice",
            "dmp_slice_in",
            "dup_apply_pairs",
            "dmp_apply_pairs",
            "dup_from_dict",
            "dup_from_raw_dict",
            "dmp_from_dict",
            "dup_to_dict",
            "dup_to_raw_dict",
            "dmp_to_dict",
            "dmp_swap",
            "dmp_permute",
            "dmp_exclude",
            "dmp_include",
            "dmp_inject",
            "dmp_eject",
            "dup_normal",
            "dmp_normal",
            "dup_convert",
            "dmp_convert",
            "dup_from_sympy",
            "dmp_from_sympy",
        ],
    )?;
    m.add("ninf", crate::polys::conv::ninf(m.py()))?;
    crate::native::add_functions(m, &["dup_random", "dup_strip", "dup_copy", "dmp_copy"])?;
    // SymPy's aliases: `dmp_LC = dup_LC` and `dmp_TC = dup_TC`.
    m.add("dmp_LC", m.getattr("dup_LC")?)?;
    m.add("dmp_TC", m.getattr("dup_TC")?)?;
    Ok(())
}
