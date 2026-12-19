//! `sympy.polys.partfrac`: the shared native operations
//! (`bela_native::ops::polys::partfrac`).

use pyo3::prelude::*;

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::native::add_functions(
        m,
        &[
            "apart",
            "apart_list",
            "assemble_partfrac_list",
            "apart_undetermined_coeffs",
            "apart_full_decomposition",
        ],
    )
}
