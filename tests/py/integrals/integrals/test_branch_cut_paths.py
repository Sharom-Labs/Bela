"""Definite integrals whose integrand crosses a branch cut of its own: the
value of the antiderivative at the ends alone says nothing there."""

import cmath
import math

import pytest

from sympy_bela.sympy import I, Integral, exp, integrate, log, pi, sqrt, symbols

x = symbols("x")
CASES = [
    (sqrt(exp(I * x)), 2 * pi, 4),
    (sqrt(1 + exp(I * x)), 2 * pi, 2 * math.pi),
    (exp(I * x) ** (1 / 3), 2 * pi, 3 * math.sqrt(3)),
    (sqrt(2 + 3 * exp(I * x)), 2 * pi, 9.40408687),
    (log(2 * exp(I * x)), 2 * pi, 2 * math.pi * math.log(2)),
    (log(1 + 2 * exp(I * x)), 2 * pi, 2 * math.pi * math.log(2)),
    (x * sqrt(exp(I * x)), 2 * pi, 12.56637061 - 4.56637061j),
    (log(exp(I * x)), 3 * pi, 0.5j * math.pi**2),
]


@pytest.mark.parametrize("integrand, end, expected", CASES, ids=str)
def test_right_or_unevaluated(integrand, end, expected):
    value = integrate(integrand, (x, 0, end))
    if not value.has(Integral):
        assert cmath.isclose(complex(value.evalf()), expected, abs_tol=1e-6)


def test_logarithm_of_a_phase():
    assert integrate(log(exp(I * x)), (x, 0, 3 * pi)).equals(I * pi**2 / 2)
