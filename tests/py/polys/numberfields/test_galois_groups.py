"""Galois group operations against pinned reference outcomes."""

import importlib

import pytest
from compat_imports import import_compat

POLYS = [
    "x**3 - 3*x + 1",
    "x**3 - 2",
    "x**4 - 5",
    "x**4 + 3*x**2 + 1",
    "x**4 - x - 1",
    "x**4 + 4*x**2 + 2",
    "x**5 - 2",
    "x**5 - x**4 - 4*x**3 + 3*x**2 + 3*x - 1",
    "x**5 + 15*x + 12",
    "x**5 - 3*x - 1",
    "x**6 - 2",
    "x**6 + x**3 + 1",
    "x**6 - 3",
    "x**6 + 3",
    "x**6 - x - 1",
    "2*x**3 + 3*x + 5",
]


def run(name, call, src):
    M = import_compat(name)
    gg = importlib.import_module(name + ".polys.numberfields.galoisgroups")
    x = M.Symbol("x")
    T = M.Poly(M.sympify(src), x)
    try:
        if call == "galois_group":
            return str(gg.galois_group(T, by_name=True))
        if call == "perm_group":
            G, alt = gg.galois_group(T.as_expr())
            return [str(G.order()), alt]
        if call == "4_root_approx":
            return str(gg._galois_group_degree_4_root_approx(T))
        if call == "5_hybrid":
            return str(gg._galois_group_degree_5_hybrid(T))
        A, U = gg.tschirnhausen_transformation(T)
        return [str(A.as_expr()), str(U.all_coeffs())]
    except Exception as e:  # noqa: BLE001 - compare the error type
        return ["error", type(e).__name__]


CASES = [("galois_group", p) for p in POLYS]
CASES += [("perm_group", p) for p in POLYS[::3]]
CASES += [("4_root_approx", p) for p in POLYS if p.startswith("x**4")]
CASES += [("5_hybrid", p) for p in POLYS if p.startswith("x**5")]
CASES += [("tschirnhausen", p) for p in POLYS[:8]]
CASES += [
    ("galois_group", "x**7 - 2"),
    ("galois_group", "x**2 - 1"),
    ("galois_group", "3"),
]


@pytest.mark.parametrize(("call", "src"), CASES)
def test_same_as_sympy(call, src, stored_sympy_reference):
    actual = run("sympy_bela", call, src)
    expected = stored_sympy_reference(
        "Galois group, generator transformation, or exception class",
        {"call": call, "polynomial": src},
        lambda: run("sympy", call, src),
    )
    assert actual == expected
