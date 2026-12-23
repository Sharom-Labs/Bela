"""Antiderivatives stay right at special parameter values, also those of rational
functions, whose answers have no `Piecewise`."""

import pytest
from integral_answers import is_antiderivative
from sympy_bela import sympy

x, a, b = sympy.symbols("x a b")


@pytest.mark.parametrize(
    ("integrand", "parameter", "value"),
    [
        (-a / (a**2 + x**2), a, 0),
        (x / (x + a) ** 3, a, 0),
        (x / (a * x + b) ** 3, b, 0),
        (x**2 / (a**2 + x**2), a, 0),
        (x**3 / (a * x**2 + b) ** 3, b, 0),
        (sympy.sqrt((x - b) * sympy.acos(a) / 2), a, 1),
        # At b = 0 the case for a = 0 has no value, and the integrand neither.
        (sympy.log((a * x + b) / x), a, 0),
    ],
)
def test_the_value_is_covered(integrand, parameter, value):
    answer = sympy.integrate(integrand, x)
    assert not answer.has(sympy.Integral)
    assert is_antiderivative(integrand, x, answer)
    special = answer.subs(parameter, value)
    assert is_antiderivative(integrand.subs(parameter, value), x, special)
