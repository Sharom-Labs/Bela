//! `sympy.polys.densetools`: the shared table's operations
//! (`bela_native::ops::polys::dense`).

use pyo3::prelude::*;

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    crate::native::add_functions(
        m,
        &[
            "dup_integrate",
            "dmp_integrate",
            "dmp_integrate_in",
            "dup_diff",
            "dmp_diff",
            "dmp_diff_in",
            "dup_eval",
            "dmp_eval",
            "dmp_eval_in",
            "dmp_eval_tail",
            "dmp_diff_eval_in",
            "dup_trunc",
            "dmp_trunc",
            "dmp_ground_trunc",
            "dup_monic",
            "dmp_ground_monic",
            "dup_content",
            "dmp_ground_content",
            "dup_primitive",
            "dmp_ground_primitive",
            "dup_extract",
            "dmp_ground_extract",
            "dup_real_imag",
            "dup_mirror",
            "dup_scale",
            "dup_shift",
            "dmp_shift",
            "dup_transform",
            "dup_compose",
            "dmp_compose",
            "dup_decompose",
            "dup_sign_variations",
            "dup_clear_denoms",
            "dmp_clear_denoms",
            "dup_revert",
            "dmp_revert",
            "dmp_lift",
            "dmp_alg_inject",
        ],
    )
}
