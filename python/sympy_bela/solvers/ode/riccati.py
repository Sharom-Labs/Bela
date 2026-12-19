"""``sympy.solvers.ode.riccati``: rational solutions of Riccati equations
(in Rust, ``bela_solvers::ode::riccati``)."""

import sys as _native_sys

import sympy_bela._sympy_bela as _native_r

__all__ = [
    "check_necessary_conds",
    "compute_m_ybar",
    "construct_c",
    "construct_c_case_1",
    "construct_c_case_2",
    "construct_c_case_3",
    "construct_d",
    "construct_d_case_4",
    "construct_d_case_5",
    "construct_d_case_6",
    "get_gen_sol_from_part_sol",
    "inverse_transform_poly",
    "limit_at_inf",
    "linsolve_dict",
    "match_riccati",
    "rational_laurent_series",
    "remove_redundant_sols",
    "riccati_inverse_normal",
    "riccati_normal",
    "riccati_reduced",
    "solve_riccati",
    "val_at_inf",
]


construct_c = _native_r._native_function("construct_c", _native_sys.modules[__name__])
construct_c_case_1 = _native_r._native_function(
    "construct_c_case_1", _native_sys.modules[__name__]
)
construct_c_case_2 = _native_r._native_function(
    "construct_c_case_2", _native_sys.modules[__name__]
)
construct_d = _native_r._native_function("construct_d", _native_sys.modules[__name__])
construct_d_case_4 = _native_r._native_function(
    "construct_d_case_4", _native_sys.modules[__name__]
)
construct_d_case_5 = _native_r._native_function(
    "construct_d_case_5", _native_sys.modules[__name__]
)
construct_d_case_6 = _native_r._native_function(
    "construct_d_case_6", _native_sys.modules[__name__]
)
inverse_transform_poly = _native_r._native_function(
    "inverse_transform_poly", _native_sys.modules[__name__]
)
limit_at_inf = _native_r._native_function("limit_at_inf", _native_sys.modules[__name__])
rational_laurent_series = _native_r._native_function(
    "rational_laurent_series", _native_sys.modules[__name__]
)
riccati_inverse_normal = _native_r._native_function(
    "riccati_inverse_normal", _native_sys.modules[__name__]
)
riccati_normal = _native_r._native_function(
    "riccati_normal", _native_sys.modules[__name__]
)
solve_riccati = _native_r._native_function(
    "solve_riccati", _native_sys.modules[__name__]
)
val_at_inf = _native_r._native_function("val_at_inf", _native_sys.modules[__name__])

construct_c_case_3 = _native_r._native_function(
    "construct_c_case_3", _native_sys.modules[__name__]
)
check_necessary_conds = _native_r._native_function(
    "check_necessary_conds", _native_sys.modules[__name__]
)
match_riccati = _native_r._native_function(
    "match_riccati", _native_sys.modules[__name__]
)
riccati_reduced = _native_r._native_function(
    "riccati_reduced", _native_sys.modules[__name__]
)

compute_m_ybar = _native_r._native_function(
    "compute_m_ybar", _native_sys.modules[__name__]
)
linsolve_dict = _native_r._native_function(
    "linsolve_dict", _native_sys.modules[__name__]
)
remove_redundant_sols = _native_r._native_function(
    "remove_redundant_sols", _native_sys.modules[__name__]
)

get_gen_sol_from_part_sol = _native_r._native_function(
    "get_gen_sol_from_part_sol", _native_sys.modules[__name__]
)
