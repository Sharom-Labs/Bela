"""The `IPolys` methods over `GF(p)` (`R.gf_add(f, g)`, round 14A's table
operations) against live SymPy 1.14: results as printed, and SymPy's
exceptions for the methods whose bodies fail (`gf_trunc`, `gf_normal`,
`gf_sqf_list`, `gf_edf_*`, a tuple-valued function through
`from_gf_dense`) and for rings over other domains."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr

# (method, argument source in terms of the ring's generator `x`).
CASES = [
    ("to_gf_dense", "3*x**2 + 4"),
    ("to_gf_dense", "0"),
    ("from_gf_dense", "[1, 2, 7]"),
    ("from_gf_dense", "[]"),
    ("gf_degree", "x**3 + 1"),
    ("gf_degree", "0"),
    ("gf_LC", "3*x**3 + 1"),
    ("gf_LC", "0"),
    ("gf_TC", "3*x**3 + 4"),
    ("gf_TC", "0"),
    ("gf_strip", "x + 1"),
    ("gf_trunc", "x"),
    ("gf_normal", "x"),
    ("gf_from_dict", "{2: 3, 0: 7}"),
    ("gf_to_dict", "3*x + 4"),
    ("gf_to_dict", "3*x + 4", "symmetric=False"),
    ("gf_from_int_poly", "[7, 3, 10]"),
    ("gf_to_int_poly", "3*x**2 + 4*x + 1"),
    ("gf_to_int_poly", "3*x**2 + 4*x + 1", "symmetric=False"),
    ("gf_neg", "3*x + 1"),
    ("gf_add_ground", "x + 1", "3"),
    ("gf_sub_ground", "x + 1", "3"),
    ("gf_mul_ground", "x + 1", "3"),
    ("gf_quo_ground", "x + 1", "3"),
    ("gf_add", "x + 1", "3*x + 2"),
    ("gf_sub", "x + 1", "3*x + 2"),
    ("gf_mul", "x + 1", "3*x + 2"),
    ("gf_sqr", "x + 2"),
    ("gf_add_mul", "x", "x + 1", "x + 2"),
    ("gf_sub_mul", "x", "x + 1", "x + 2"),
    ("gf_div", "x**3", "x + 1"),
    ("gf_div", "x", "0"),
    ("gf_rem", "x**3", "x + 1"),
    ("gf_quo", "x**3", "x + 1"),
    ("gf_exquo", "x**2 - 1", "x + 1"),
    ("gf_exquo", "x**3", "x + 1"),
    ("gf_lshift", "x + 1", "2"),
    ("gf_rshift", "x**3 + x", "1"),
    ("gf_pow", "x + 1", "3"),
    ("gf_pow_mod", "x + 1", "7", "x**2 + 2"),
    ("gf_cofactors", "x**2 - 1", "x**2 + 2*x + 1"),
    ("gf_gcd", "x**2 - 1", "x**2 + 2*x + 1"),
    ("gf_lcm", "x**2 - 1", "x**2 + 2*x + 1"),
    ("gf_gcdex", "x**2 - 1", "x + 2"),
    ("gf_monic", "3*x + 1"),
    ("gf_diff", "x**3 + 2*x"),
    ("gf_eval", "x**2 + 1", "2"),
    ("gf_multi_eval", "x**2 + 1", "[0, 1, 2]"),
    ("gf_compose", "x**2 + 1", "x + 1"),
    ("gf_compose_mod", "x**2 + 1", "x + 1", "x**3 + 2"),
    ("gf_trace_map", "x + 1", "x", "x", "2", "x**3 + x + 1"),
    ("gf_irred_p_ben_or", "x**2 + 2"),
    ("gf_irred_p_rabin", "x**2 + 2"),
    ("gf_irreducible_p", "x**2 + 1"),
    ("gf_sqf_p", "x**2 + 2*x + 1"),
    ("gf_sqf_part", "x**3 + 2*x**2 + x"),
    ("gf_sqf_list", "x**2"),
    ("gf_sqf_list", "x**3 + 2*x**2 + x"),
    ("gf_Qmatrix", "x**2 + 2"),
    ("gf_berlekamp", "x**2 + 1"),
    ("gf_ddf_zassenhaus", "x**3 + 1"),
    ("gf_edf_zassenhaus", "x**2 + 1", "1"),
    ("gf_ddf_shoup", "x**3 + 1"),
    ("gf_edf_shoup", "x**2 + 1", "1"),
    ("gf_zassenhaus", "x**2 + 1"),
    ("gf_shoup", "x**2 + 1"),
    ("gf_factor_sqf", "x**2 + 1"),
    ("gf_factor_sqf", "x**2 + 1", "method='berlekamp'"),
    ("gf_factor_sqf", "x**2 + 1", "method='foo'"),
    ("gf_factor", "x**3 + 1"),
    ("gf_factor", "2*x**4 + 3*x**2 + 1"),
]


def run(lib, dom, method, args):
    R, x = lib.ring("x", dom(lib))
    ns = {"x": x, "R": R}
    pos = [a for a in args if "=" not in a]
    kw = [a for a in args if "=" in a]
    src = f"R.{method}({', '.join(pos + kw)})"
    try:
        return ("ok", repr(eval(src, ns)))
    except Exception as e:  # noqa: BLE001 - oracle comparison
        return (type(e).__name__, str(e))


@pytest.mark.parametrize("case", CASES, ids=lambda c: f"{c[0]}{c[1:]}")
@pytest.mark.parametrize("p", [5, 7])
def test_gf_method_matches_sympy(case, p):
    method, *args = case
    assert run(sr, lambda lib: lib.FF(p), method, args) == run(
        sp, lambda lib: lib.FF(p), method, args
    )


@pytest.mark.parametrize(
    "case",
    [
        c
        for c in CASES
        if c[0] in {"gf_add", "gf_from_dict", "gf_degree", "gf_from_int_poly"}
    ],
    ids=lambda c: c[0],
)
def test_gf_method_over_zz_fails_as_sympy(case):
    method, *args = case
    assert run(sr, lambda lib: lib.ZZ, method, args) == run(
        sp, lambda lib: lib.ZZ, method, args
    )
