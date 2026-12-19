"""The deprecated ``sympy.polys.solvers.RawMatrix``: its entries, its
``ring`` and the normal forms that read it, against SymPy."""

import warnings

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CASES = [
    "M([[12, 6, 4, 8], [3, 9, 6, 12], [2, 16, 14, 28], [20, 10, 10, 20]])",
    "M([[1, Rational(1, 2)], [3, 4]])",
    "M([[Poly(x - 1), Poly(1, x)], [0, Poly(x)]])",
    "M([[Poly(x - 1, domain='QQ'), 2], [Rational(1, 3), Poly(y, x)]])",
    "M([[x, 1]])",
    "smith_normal_form(M([[12, 6, 4, 8], [3, 9, 6, 12], [2, 16, 14, 28], [20, 10, 10, 20]]))",
    (
        "invariant_factors(M([[Poly(x - 1), Poly(1, x), Poly(-1, x)],"
        " [0, Poly(x), Poly(-1, x)], [Poly(0, x), Poly(-1, x), Poly(x)]]))"
    ),
    "smith_normal_form(M([[2, 4]]))",
]


def run(mod, expr):
    ns = {}
    exec(  # noqa: S102
        f"from {mod} import *\n"
        f"from {mod}.polys.solvers import RawMatrix as M\n"
        f"from {mod}.matrices.normalforms import smith_normal_form, invariant_factors",
        ns,
    )
    ns.update(x=ns["Symbol"]("x"), y=ns["Symbol"]("y"))
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        try:
            e = eval(expr, ns)
        except Exception as ex:  # noqa: BLE001
            return ("err", type(ex).__name__)
    ring = getattr(e, "ring", None)
    return ("ok", type(e).__name__, str(e), str(ring))


@pytest.mark.parametrize("expr", CASES)
def test_matches_sympy(expr, sympy_reference):
    expected = sympy_reference.expected_value(
        ("raw_matrix", expr), lambda: run(sympy.__name__, expr)
    )
    assert run(sympy_bela.__name__, expr) == expected
