HOMES = {}
MODULE_OPS = {}

HOMES["nD"] = "functions.combinatorial.numbers"

MODULE_OPS.update(
    {
        "E1": "functions.special.error_functions",
        "Eijk": "functions.special.tensor_functions",
        "Ynm_c": "functions.special.spherical_harmonics",
        "bspline_basis": "functions.special.bsplines",
        "bspline_basis_set": "functions.special.bsplines",
        "interpolating_spline": "functions.special.bsplines",
        "jacobi_normalized": "functions.special.polynomials",
        "jn_zeros": "functions.special.bessel",
        "piecewise_exclusive": "functions.elementary.piecewise",
        "piecewise_fold": "functions.elementary.piecewise",
        "polarify": "functions.elementary.complexes",
        "real_root": "functions.elementary.miscellaneous",
        "unbranched_argument": "functions.elementary.complexes",
        "unpolarify": "functions.elementary.complexes",
        "stirling": "functions.combinatorial.numbers",
        "match_real_imag": "functions.elementary.exponential",
        "eval_levicivita": "functions.special.tensor_functions",
    }
)

MODULE_OPS.update({"intlike": "functions.special.gamma_functions"})
