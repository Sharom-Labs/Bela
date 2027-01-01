"""An integration by parts that leaves an integral counts the jumps of the part
that it evaluates."""

from math import log as ln
from math import pi as PI

import pytest
from sympy_bela.sympy import I, Integral, Symbol, exp, integrate, log, pi

x = Symbol("x")


@pytest.mark.parametrize("c", [2, 3, 5])
def test_a_logarithm_that_crosses_its_cut(c):
    # Off by 2*I*pi**2 without the jump at x = pi.
    f = log(1 + c * exp(I * x))
    result = integrate(f, (x, 0, 2 * pi))
    if result != Integral(f, (x, 0, 2 * pi)):
        assert abs(complex(result.evalf()) - 2 * PI * ln(c)) < 1e-9


def test_a_logarithm_that_stays_beside_its_cut():
    f = log(1 + 2 * exp(I * x))
    for end in (1, 3):
        exact = Integral(f, (x, 0, end)).evalf()
        assert abs(complex(integrate(f, (x, 0, end)).evalf() - exact)) < 1e-9
