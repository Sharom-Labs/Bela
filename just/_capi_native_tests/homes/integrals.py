HOMES = {}
MODULE_OPS = {}

HOMES.update(
    {
        "manualintegrate": "integrals.manualintegrate",
        "integral_steps": "integrals.manualintegrate",
    }
)

HOMES.update(
    dict.fromkeys(
        [
            "add_rule",
            "cancel_rule",
            "constant_rule",
            "derivative_rule",
            "dirac_delta_rule",
            "distribute_expand_rule",
            "exp_rule",
            "fallback_rule",
            "heaviside_rule",
            "hyperbolic_rule",
            "inverse_trig_rule",
            "mul_rule",
            "nested_pow_rule",
            "orthogonal_poly_rule",
            "partial_fractions_rule",
            "parts_rule",
            "power_rule",
            "quadratic_denom_rule",
            "special_function_rule",
            "sqrt_linear_rule",
            "sqrt_quadratic_rule",
            "substitution_rule",
            "trig_cotcsc_rule",
            "trig_expand_rule",
            "trig_powers_products_rule",
            "trig_product_rule",
            "trig_rule",
            "trig_sincos_rule",
            "trig_sindouble_rule",
            "trig_substitution_rule",
            "trig_tansec_rule",
        ],
        "integrals.manualintegrate",
    )
)

HOMES.update(
    dict.fromkeys(
        [
            "gauss_legendre",
            "gauss_laguerre",
            "gauss_hermite",
            "gauss_chebyshev_t",
            "gauss_chebyshev_u",
            "gauss_gen_laguerre",
            "gauss_jacobi",
            "gauss_lobatto",
        ],
        "integrals.quadrature",
    )
)

HOMES["mellin_transform"] = "integrals.transforms"

HOMES["inverse_mellin_transform"] = "integrals.transforms"

HOMES["fourier_transform"] = "integrals.transforms"

HOMES["inverse_fourier_transform"] = "integrals.transforms"

HOMES["sine_transform"] = "integrals.transforms"

HOMES["inverse_sine_transform"] = "integrals.transforms"

HOMES["cosine_transform"] = "integrals.transforms"

HOMES["inverse_cosine_transform"] = "integrals.transforms"

HOMES["hankel_transform"] = "integrals.transforms"

HOMES["inverse_hankel_transform"] = "integrals.transforms"

HOMES["laplace_transform"] = "integrals.laplace"

HOMES["inverse_laplace_transform"] = "integrals.laplace"

HOMES["expand_dirac_delta"] = "integrals.laplace"

HOMES["line_integrate"] = "integrals.integrals"

HOMES["find_substitutions"] = "integrals.manualintegrate"

HOMES["manual_subs"] = "integrals.manualintegrate"

HOMES["heaviside_pattern"] = "integrals.manualintegrate"

HOMES["laplace_correspondence"] = "integrals.laplace"

HOMES["laplace_initial_conds"] = "integrals.laplace"

HOMES["manual_diff"] = "integrals.manualintegrate"

HOMES["components"] = "integrals.heurisch"

HOMES["heurisch"] = "integrals.heurisch"

HOMES["heurisch_wrapper"] = "integrals.heurisch"

HOMES["change_mul"] = "integrals.deltafunctions"

HOMES["deltaintegrate"] = "integrals.deltafunctions"

HOMES["singularityintegrate"] = "integrals.singularityfunctions"

HOMES["trigintegrate"] = "integrals.trigonometry"

HOMES["ratint"] = "integrals.rationaltools"

HOMES["ratint_ratpart"] = "integrals.rationaltools"

HOMES["ratint_logpart"] = "integrals.rationaltools"

HOMES["log_to_atan"] = "integrals.rationaltools"

HOMES["log_to_real"] = "integrals.rationaltools"

HOMES["meijerint_definite"] = "integrals.meijerint"

HOMES["meijerint_indefinite"] = "integrals.meijerint"

HOMES["meijerint_inversion"] = "integrals.meijerint"

MODULE_OPS["intpoly.polytope_integrate"] = "integrals.intpoly"

MODULE_OPS["intpoly.decompose"] = "integrals.intpoly"

MODULE_OPS["intpoly.hyperplane_parameters"] = "integrals.intpoly"

MODULE_OPS["intpoly.is_vertex"] = "integrals.intpoly"

MODULE_OPS["intpoly.best_origin"] = "integrals.intpoly"

MODULE_OPS["intpoly.integration_reduction"] = "integrals.intpoly"

MODULE_OPS["intpoly.lineseg_integrate"] = "integrals.intpoly"

MODULE_OPS["intpoly.main_integrate"] = "integrals.intpoly"

MODULE_OPS["intpoly.main_integrate3d"] = "integrals.intpoly"

MODULE_OPS["intpoly.norm"] = "integrals.intpoly"

MODULE_OPS["intpoly.distance_to_side"] = "integrals.intpoly"

MODULE_OPS["intpoly.polygon_integrate"] = "integrals.intpoly"

MODULE_OPS["intpoly.gradient_terms"] = "integrals.intpoly"

MODULE_OPS["intpoly.intersection"] = "integrals.intpoly"

MODULE_OPS["intpoly.point_sort"] = "integrals.intpoly"

MODULE_OPS["intpoly.left_integral2D"] = "integrals.intpoly"

MODULE_OPS["intpoly.left_integral3D"] = "integrals.intpoly"

MODULE_OPS["intpoly.cross_product"] = "integrals.intpoly"

MODULE_OPS["intpoly.strip"] = "integrals.intpoly"

MODULE_OPS["intpoly.integration_reduction_dynamic"] = "integrals.intpoly"

MODULE_OPS["risch.integer_powers"] = "integrals.risch"

MODULE_OPS["risch.gcdex_diophantine"] = "integrals.risch"

MODULE_OPS["risch.as_poly_1t"] = "integrals.risch"

MODULE_OPS["risch.get_case"] = "integrals.risch"

MODULE_OPS["prde.prde_normal_denom"] = "integrals.prde"

MODULE_OPS["prde.prde_special_denom"] = "integrals.prde"

MODULE_OPS["prde.prde_linear_constraints"] = "integrals.prde"

MODULE_OPS["prde.poly_linear_constraints"] = "integrals.prde"

MODULE_OPS["prde.constant_system"] = "integrals.prde"

MODULE_OPS["prde.prde_spde"] = "integrals.prde"

MODULE_OPS["prde.prde_no_cancel_b_large"] = "integrals.prde"

MODULE_OPS["prde.prde_no_cancel_b_small"] = "integrals.prde"

MODULE_OPS["prde.prde_cancel_liouvillian"] = "integrals.prde"

MODULE_OPS["prde.param_poly_rischDE"] = "integrals.prde"

MODULE_OPS["prde.param_rischDE"] = "integrals.prde"

MODULE_OPS["prde.limited_integrate_reduce"] = "integrals.prde"

MODULE_OPS["prde.limited_integrate"] = "integrals.prde"

MODULE_OPS["prde.parametric_log_deriv_heu"] = "integrals.prde"

MODULE_OPS["prde.is_deriv_k"] = "integrals.prde"

MODULE_OPS["prde.is_log_deriv_k_t_radical"] = "integrals.prde"

MODULE_OPS["prde.is_log_deriv_k_t_radical_in_field"] = "integrals.prde"

MODULE_OPS["prde.parametric_log_deriv"] = "integrals.prde"

MODULE_OPS["risch.laurent_series"] = "integrals.risch"

MODULE_OPS["risch.residue_reduce"] = "integrals.risch"

MODULE_OPS["risch.residue_reduce_to_basic"] = "integrals.risch"

MODULE_OPS["risch.residue_reduce_derivation"] = "integrals.risch"

MODULE_OPS["risch.integrate_primitive_polynomial"] = "integrals.risch"

MODULE_OPS["risch.integrate_primitive"] = "integrals.risch"

MODULE_OPS["risch.integrate_hyperexponential_polynomial"] = "integrals.risch"

MODULE_OPS["risch.integrate_hyperexponential"] = "integrals.risch"

MODULE_OPS["risch.integrate_hypertangent_polynomial"] = "integrals.risch"

MODULE_OPS["risch.integrate_nonlinear_no_specials"] = "integrals.risch"

MODULE_OPS["risch.risch_integrate"] = "integrals.risch"

MODULE_OPS["risch.frac_in"] = "integrals.risch"

MODULE_OPS["rde.weak_normalizer"] = "integrals.rde"

MODULE_OPS["rde.normal_denom"] = "integrals.rde"

MODULE_OPS["rde.special_denom"] = "integrals.rde"

MODULE_OPS["rde.bound_degree"] = "integrals.rde"

MODULE_OPS["rde.spde"] = "integrals.rde"

MODULE_OPS["rde.no_cancel_b_large"] = "integrals.rde"

MODULE_OPS["rde.no_cancel_b_small"] = "integrals.rde"

MODULE_OPS["rde.no_cancel_equal"] = "integrals.rde"

MODULE_OPS["rde.cancel_primitive"] = "integrals.rde"

MODULE_OPS["rde.cancel_exp"] = "integrals.rde"

MODULE_OPS["rde.solve_poly_rde"] = "integrals.rde"

MODULE_OPS["rde.rischDE"] = "integrals.rde"

for _risch_algorithm in (
    "derivation",
    "splitfactor",
    "splitfactor_sqf",
    "canonical_representation",
    "hermite_reduce",
    "polynomial_reduce",
    "recognize_derivative",
    "recognize_log_derivative",
):
    MODULE_OPS["risch." + _risch_algorithm] = "integrals.risch"

MODULE_OPS["real_imag"] = "integrals.prde"

MODULE_OPS["order_at"] = "integrals.rde"

MODULE_OPS["order_at_oo"] = "integrals.rde"
