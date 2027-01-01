"""The polynomial RDE builds its monomials ``Poly(lc/lc*t**m, t,
expand=False)``: with float coefficients the unexpanded leading
coefficient keeps the EX domain and the remainder cancels exactly
(issue 25886), against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from integral_answers import is_antiderivative

CASES = [
    "risch_integrate((1 - x)*exp(Float('0.937098661')*I*x), x)",
    "risch_integrate(x*exp(Float('0.937098661')*I*x), x)",
    "risch_integrate((1 - x)*exp(Float('0.937098661')*x), x)",
    "risch_integrate((2 - 3*x + x**2)*exp(Float('0.3')*I*x), x)",
    (
        "no_cancel_b_large(Poly(Float('0.937098661')*I, x, domain='CC'),"
        " Poly(-1.0*x + 1.0, x, domain='CC'), 1, DifferentialExtension(x, x))"
    ),
    (
        "no_cancel_b_large(Poly(Float('0.937098661')*I, x, domain='EX'),"
        " Poly(-1.0*x + 1.0, x, domain='EX'), 1, DifferentialExtension(x, x))"
    ),
]


def run(mod, expr):
    ns = {}
    exec(  # noqa: S102
        f"from {mod} import *\n"
        f"from {mod}.integrals.risch import risch_integrate, DifferentialExtension\n"
        f"from {mod}.integrals.rde import no_cancel_b_large",
        ns,
    )
    ns.update(x=ns["Symbol"]("x"), y=ns["Symbol"]("y"))
    try:
        e = eval(expr, ns)
    except Exception as ex:  # noqa: BLE001
        return ("err", type(ex).__name__)
    return ("ok", ns["srepr"](e))


@pytest.mark.parametrize("expr", CASES)
def test_matches_sympy(expr, sympy_reference):
    expected = sympy_reference.expected_value(
        ("rde_unexpanded_monomials", expr), lambda: run(sympy.__name__, expr)
    )
    if expr == "risch_integrate(x*exp(Float('0.937098661')*I*x), x)":
        # SymPy claims that there is no elementary antiderivative; there is one.
        assert "NonElementaryIntegral" in expected[1]
        expected = (
            "ok",
            expected[1].replace("NonElementaryIntegral", "Integral"),
        )
    assert run(sympy_bela.__name__, expr) == expected


def test_integrate():
    x, y = sympy_bela.symbols("x y")
    f = (1 - x) * sympy_bela.exp(0.937098661j * x)
    primitive = sympy_bela.integrate(f, x)
    assert is_antiderivative(f, x, primitive)
    definite = sympy_bela.integrate(f, (x, y, 1.0))
    difference = primitive.subs(x, 1) - primitive.subs(x, y) - definite
    for point in (-2, sympy_bela.Rational(1, 3), 4):
        assert abs(sympy_bela.N(difference.subs(y, point))) < 1e-13
