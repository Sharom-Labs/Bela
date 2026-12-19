"""Sylvester's and Bézout's matrices and the Euclidean, Sturmian and
subresultant remainder sequences (``sympy.polys.subresultants_qq_zz``):
operations of the shared native table."""

import sys

import sympy_bela._sympy_bela as _r

__all__ = [
    "backward_eye",
    "bezout",
    "compute_sign",
    "euclid_amv",
    "euclid_pg",
    "euclid_q",
    "find_degree",
    "modified_subresultants_amv",
    "modified_subresultants_bezout",
    "modified_subresultants_pg",
    "modified_subresultants_sylv",
    "process_matrix_output",
    "quo_z",
    "rem_z",
    "res",
    "res_q",
    "res_z",
    "rotate_l",
    "rotate_r",
    "row2poly",
    "sign_seq",
    "sturm_amv",
    "sturm_pg",
    "sturm_q",
    "subresultants_amv",
    "subresultants_amv_q",
    "subresultants_bezout",
    "subresultants_pg",
    "subresultants_rem",
    "subresultants_sylv",
    "subresultants_vv",
    "subresultants_vv_2",
    "sylvester",
]

backward_eye = _r._native_function("backward_eye", sys.modules[__name__])
bezout = _r._native_function("bezout", sys.modules[__name__])
compute_sign = _r._native_function("compute_sign", sys.modules[__name__])
euclid_amv = _r._native_function("euclid_amv", sys.modules[__name__])
euclid_pg = _r._native_function("euclid_pg", sys.modules[__name__])
euclid_q = _r._native_function("euclid_q", sys.modules[__name__])
modified_subresultants_amv = _r._native_function(
    "modified_subresultants_amv", sys.modules[__name__]
)
modified_subresultants_bezout = _r._native_function(
    "modified_subresultants_bezout", sys.modules[__name__]
)
modified_subresultants_pg = _r._native_function(
    "modified_subresultants_pg", sys.modules[__name__]
)
modified_subresultants_sylv = _r._native_function(
    "modified_subresultants_sylv", sys.modules[__name__]
)
process_matrix_output = _r._native_function(
    "process_matrix_output", sys.modules[__name__]
)
quo_z = _r._native_function("quo_z", sys.modules[__name__])
rem_z = _r._native_function("rem_z", sys.modules[__name__])
res = _r._native_function("res", sys.modules[__name__])
res_q = _r._native_function("res_q", sys.modules[__name__])
res_z = _r._native_function("res_z", sys.modules[__name__])
rotate_l = _r._native_function("rotate_l", sys.modules[__name__])
rotate_r = _r._native_function("rotate_r", sys.modules[__name__])
sign_seq = _r._native_function("sign_seq", sys.modules[__name__])
sturm_amv = _r._native_function("sturm_amv", sys.modules[__name__])
sturm_pg = _r._native_function("sturm_pg", sys.modules[__name__])
sturm_q = _r._native_function("sturm_q", sys.modules[__name__])
subresultants_amv = _r._native_function("subresultants_amv", sys.modules[__name__])
subresultants_amv_q = _r._native_function("subresultants_amv_q", sys.modules[__name__])
subresultants_bezout = _r._native_function(
    "subresultants_bezout", sys.modules[__name__]
)
subresultants_pg = _r._native_function("subresultants_pg", sys.modules[__name__])
subresultants_rem = _r._native_function("subresultants_rem", sys.modules[__name__])
subresultants_sylv = _r._native_function("subresultants_sylv", sys.modules[__name__])
subresultants_vv = _r._native_function("subresultants_vv", sys.modules[__name__])
subresultants_vv_2 = _r._native_function("subresultants_vv_2", sys.modules[__name__])
sylvester = _r._native_function("sylvester", sys.modules[__name__])

row2poly = _r._native_function("row2poly", sys.modules[__name__])
find_degree = _r._native_function("find_degree", sys.modules[__name__])
