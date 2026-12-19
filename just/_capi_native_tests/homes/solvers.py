HOMES = {}
MODULE_OPS = {}

HOMES.update(
    {"solveset_real": "solvers.solveset", "solveset_complex": "solvers.solveset"}
)

HOMES["checksysodesol"] = "solvers.ode.subscheck"

HOMES["construct_c_case_3"] = "solvers.ode.riccati"

HOMES["check_necessary_conds"] = "solvers.ode.riccati"

HOMES["match_riccati"] = "solvers.ode.riccati"

HOMES["riccati_reduced"] = "solvers.ode.riccati"

HOMES["get_gen_sol_from_part_sol"] = "solvers.ode.riccati"

HOMES["bivariate_type"] = "solvers.bivariate"

HOMES["lpmin"] = "solvers.simplex"

HOMES["lpmax"] = "solvers.simplex"

HOMES["compute_m_ybar"] = "solvers.ode.riccati"

HOMES["linsolve_dict"] = "solvers.ode.riccati"

HOMES["remove_redundant_sols"] = "solvers.ode.riccati"

MODULE_OPS.update(
    {
        "pde_separate": "solvers.pde",
        "pde_separate_add": "solvers.pde",
        "pde_separate_mul": "solvers.pde",
        "solve_ics": "solvers.ode.ode",
        "odesimp": "solvers.ode.ode",
        "_invert": "solvers.solveset",
    }
)

MODULE_OPS["decompogen"] = "solvers.decompogen"

MODULE_OPS["compogen"] = "solvers.decompogen"

MODULE_OPS["rsolve_poly"] = "solvers.recurr"

MODULE_OPS["rsolve_ratio"] = "solvers.recurr"

MODULE_OPS["rsolve_hyper"] = "solvers.recurr"

MODULE_OPS["solve_poly_inequality"] = "solvers.inequalities"

MODULE_OPS["solve_poly_inequalities"] = "solvers.inequalities"

MODULE_OPS["solve_rational_inequalities"] = "solvers.inequalities"

MODULE_OPS["reduce_rational_inequalities"] = "solvers.inequalities"

MODULE_OPS["reduce_abs_inequality"] = "solvers.inequalities"

MODULE_OPS["reduce_abs_inequalities"] = "solvers.inequalities"

MODULE_OPS["solve_univariate_inequality"] = "solvers.inequalities"

MODULE_OPS["reduce_inequalities"] = "solvers.inequalities"

MODULE_OPS["invert_real"] = "solvers.solveset"

MODULE_OPS["linear_eq_to_matrix"] = "solvers.solveset"

MODULE_OPS["domain_check"] = "solvers.solveset"

MODULE_OPS["linear_coeffs"] = "solvers.solveset"

MODULE_OPS["solvify"] = "solvers.solveset"

MODULE_OPS["solve_decomposition"] = "solvers.solveset"

MODULE_OPS["constant_renumber"] = "solvers.ode.ode"

MODULE_OPS["constantsimp"] = "solvers.ode.ode"

MODULE_OPS["homogeneous_order"] = "solvers.ode.ode"

MODULE_OPS["ode_sol_simplicity"] = "solvers.ode.ode"

MODULE_OPS["ode_order"] = "solvers.deutils"

MODULE_OPS["sub_func_doit"] = "solvers.ode.subscheck"

MODULE_OPS["solve_linear"] = "solvers.solvers"

MODULE_OPS["denoms"] = "solvers.solvers"

MODULE_OPS["unrad"] = "solvers.solvers"

MODULE_OPS["construct_c"] = "solvers.ode.riccati"

MODULE_OPS["construct_c_case_1"] = "solvers.ode.riccati"

MODULE_OPS["construct_c_case_2"] = "solvers.ode.riccati"

MODULE_OPS["construct_d"] = "solvers.ode.riccati"

MODULE_OPS["construct_d_case_4"] = "solvers.ode.riccati"

MODULE_OPS["construct_d_case_5"] = "solvers.ode.riccati"

MODULE_OPS["construct_d_case_6"] = "solvers.ode.riccati"

MODULE_OPS["inverse_transform_poly"] = "solvers.ode.riccati"

MODULE_OPS["limit_at_inf"] = "solvers.ode.riccati"

MODULE_OPS["rational_laurent_series"] = "solvers.ode.riccati"

MODULE_OPS["riccati_inverse_normal"] = "solvers.ode.riccati"

MODULE_OPS["riccati_normal"] = "solvers.ode.riccati"

MODULE_OPS["solve_riccati"] = "solvers.ode.riccati"

MODULE_OPS["val_at_inf"] = "solvers.ode.riccati"

MODULE_OPS["factor_system"] = "solvers.polysys"

MODULE_OPS["factor_system_bool"] = "solvers.polysys"

MODULE_OPS["factor_system_cond"] = "solvers.polysys"

MODULE_OPS["factor_system_poly"] = "solvers.polysys"

MODULE_OPS["solve_poly_system"] = "solvers.polysys"

MODULE_OPS["solve_triangulated"] = "solvers.polysys"

MODULE_OPS["det_perm"] = "solvers.solvers"

MODULE_OPS["det_minor"] = "solvers.solvers"

MODULE_OPS["det_quick"] = "solvers.solvers"

MODULE_OPS["inv_quick"] = "solvers.solvers"

MODULE_OPS["solve_linear_system"] = "solvers.solvers"

MODULE_OPS["minsolve_linear_system"] = "solvers.solvers"

MODULE_OPS["solve_linear_system_LU"] = "solvers.solvers"

MODULE_OPS["solve_undetermined_coeffs"] = "solvers.solvers"

MODULE_OPS["matrix_exp"] = "solvers.ode.systems"

MODULE_OPS["matrix_exp_jordan_form"] = "solvers.ode.systems"

MODULE_OPS["linodesolve_type"] = "solvers.ode.systems"

MODULE_OPS["linodesolve"] = "solvers.ode.systems"

MODULE_OPS["linear_ode_to_matrix"] = "solvers.ode.systems"

MODULE_OPS["canonical_odes"] = "solvers.ode.systems"

MODULE_OPS["dsolve_system"] = "solvers.ode.systems"

MODULE_OPS["diophantine"] = "solvers.diophantine.diophantine"

MODULE_OPS["diop_solve"] = "solvers.diophantine.diophantine"
