"""Numeric simplify candidates retain values and honor the public options."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize(
    "source",
    [
        "atan(sqrt(2)) + atan(1/sqrt(2))",
        "pi/4 - atan(1)",
        "acos(Rational(1, 3)) - atan(sqrt(8))",
        "sqrt(2)/(1 + sqrt(2))",
        "log(2) + log(3) - log(6)",
        "sin(pi/7)**2 + cos(pi/7)**2",
        "Rational(7, 3)*pi - 2*pi",
        "(sqrt(2) + sqrt(3))**2",
    ],
)
@pytest.mark.parametrize(
    "opts",
    [{}, {"doit": False}, {"ratio": 1}, {"ratio": float("inf")}, {"inverse": True}],
)
def test_numeric_candidate_results(source, opts):
    expected = sympy.simplify(sympy.sympify(source), **opts)
    actual = sympy_bela.simplify(sympy_bela.sympify(source), **opts)
    # Compare the live result in the independent engine at high precision,
    # allowing mathematically equivalent simplification choices.
    difference = sympy.sympify(str(actual)) - expected
    assert abs(difference.evalf(40)) < sympy.Float("1e-35")


def test_symbolic_user_defined_function_is_preserved():
    class Probe(sympy_bela.Function):
        @classmethod
        def eval(cls, arg):
            return None

    x = sympy_bela.Symbol("x")
    expr = Probe(x) + sympy_bela.sin(x) ** 2 + sympy_bela.cos(x) ** 2
    result = sympy_bela.simplify(expr)
    assert result == Probe(x) + 1
