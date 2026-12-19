"""Reviewed shared-API cases: the dense functions over `GF(p)` and the
`IPolys` methods that call them."""

from _native_case_types import DP, RG, D, X

_K = "GF(11)"
_G = DP(_K, "x")
_R = RG("GF(11)[x]")


def _f(text):
    return X(_G, text)


CASES = [
    ("dup_gf_sqf_part", [[1, 0, 0, 8, 3, 10], D(_K)], {}),
    ("dup_gf_sqf_part", [[1, 2, 1], D(_K)], {}),
    ("dup_gf_sqf_part", [[], D(_K)], {}),
    ("dup_gf_sqf_list", [[1, 0, 0, 8, 3, 10], D(_K)], {}),
    ("dup_gf_sqf_list", [[2, 4, 2], D(_K)], {}),
    ("dup_gf_sqf_list", [[1, 3, 3, 1, 0], D(_K)], {"all": False}),
    ("dup_gf_sqf_list", [[7], D(_K)], {}),
    ("dup_gf_sqf_list", [[1, 2, 1], D(_K)], {"all": True}),
    ("dup_gf_factor", [[1, 0, 0, 8, 3, 10], D(_K)], {}),
    ("dup_gf_factor", [[3, 0, 0, 8, 3, 10], D(_K)], {}),
    ("dup_gf_factor", [[1, 0, 10], D(_K)], {}),
    ("dup_gf_factor", [[2, 4, 2], D("GF(5)")], {}),
    ("dup_gf_factor", [[4], D(_K)], {}),
    ("IPolys.dup_gf_sqf_part", [_R, _f("x**5 + 8*x**2 + 3*x + 10")], {}),
    ("IPolys.dup_gf_sqf_part", [_R, _f("x**2 + 2*x + 1")], {}),
    ("IPolys.dup_gf_sqf_list", [_R, _f("x**5 + 8*x**2 + 3*x + 10")], {}),
    ("IPolys.dup_gf_sqf_list", [_R, _f("2*x**2 + 4*x + 2")], {}),
    ("IPolys.dup_gf_sqf_list", [_R, _f("x**2 + 2*x + 1")], {"all": True}),
    ("IPolys.dup_gf_factor", [_R, _f("3*x**5 + 8*x**2 + 3*x + 10")], {}),
    ("IPolys.dup_gf_factor", [_R, _f("x**2 - 1")], {}),
    ("IPolys.dup_gf_factor", [_R, _f("2*x**2 + 4*x + 2")], {}),
]
