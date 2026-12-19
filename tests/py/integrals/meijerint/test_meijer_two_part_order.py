"""``_rewrite2`` tries the integrand's two-factor splits in
``multiset_partitions(sorted factors, 2)`` order (distinct, repeated and
all-equal factors), so the Mellin route and its printed result follow
SymPy's, against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

CASES = [
    "meijerint_definite(exp(-(x - a)**2)*exp(-(x - b)**2), x, 0, oo)",
    "meijerint_definite(exp(-(x - a)**2)*exp(-(x - b)**2)*exp(c*x), x, 0, oo)",
    "meijerint_definite(x**2*exp(-x)*sin(x), x, 0, oo)",
    "meijerint_definite(x*exp(-x)*besselj(0, x), x, 0, oo)",
    "meijerint_definite(exp(-x)*exp(-x)*exp(-x)*sin(x), x, 0, oo)",
    "meijerint_definite(exp(-a*x)*exp(-b*x)*cos(x)*cos(x), x, 0, oo)",
]


def run(mod, expr):
    ns = {}
    exec(  # noqa: S102
        f"from {mod} import *\nfrom {mod}.integrals.meijerint import meijerint_definite",
        ns,
    )
    ns["x"] = ns["Symbol"]("x")
    for n in "abc":
        ns[n] = ns["Symbol"](n, positive=True)
    try:
        e = eval(expr, ns)
    except Exception as ex:  # noqa: BLE001
        return ("err", type(ex).__name__)
    return ("ok", ns["srepr"](e))


@pytest.mark.parametrize("expr", CASES)
def test_matches_sympy(expr, sympy_reference):
    expected = sympy_reference.expected_value(
        ("meijer_two_part_order", expr), lambda: run(sympy.__name__, expr)
    )
    assert run(sympy_bela.__name__, expr) == expected
