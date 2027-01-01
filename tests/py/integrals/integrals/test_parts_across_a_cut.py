"""An integration by parts that leaves an integral counts the jumps of the part
that it evaluates."""

from math import log as ln
from math import pi as PI

import pytest
from sympy_bela.sympy import I, Integral, Symbol, atan, exp, integrate, log, pi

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


def test_a_logarithm_that_crosses_its_cut_for_some_parameters():
    # log(1 + 2*exp(5*I*x)) crosses at pi/5, and log(1 + 2*exp(I*x)) doesn't.
    r = Symbol("r", real=True)
    f = log(1 + 2 * exp(I * r * x))
    result = integrate(f, (x, 0, 1))
    if result != Integral(f, (x, 0, 1)):
        value = complex(result.subs(r, 5).evalf())
        assert abs(value - (0.6051820457 + 0.1116137923j)) < 1e-5


def test_limits_in_either_order():
    for f, end in (
        (atan(2 * exp(I * x)), pi),
        (x * log(1 + 2 * exp(I * x)), 2 * pi),
    ):
        there, back = integrate(f, (x, 0, end)), integrate(f, (x, end, 0))
        if isinstance(there, Integral) or isinstance(back, Integral):
            continue
        assert abs(complex((there + back).evalf())) < 1e-9
