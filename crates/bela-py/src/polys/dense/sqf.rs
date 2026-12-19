//! `sympy.polys.sqfreetools`: the shared table's operations
//! (`bela_native::ops::polys::dense::sqf`).

use pyo3::prelude::*;

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::native::add_functions(
        m,
        &[
            "dup_sqf_p",
            "dmp_sqf_p",
            "dup_sqf_part",
            "dmp_sqf_part",
            "dup_gf_sqf_part",
            "dup_gf_sqf_list",
            "dup_sqf_list",
            "dup_sqf_list_include",
            "dmp_sqf_list",
            "dmp_sqf_list_include",
            "dup_gff_list",
            "dmp_gff_list",
            "dup_sqf_norm",
            "dmp_sqf_norm",
            "dmp_norm",
        ],
    )
}
