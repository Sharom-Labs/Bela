"""Limits of functions that jump, inside other functions."""

import pytest

from sympy_bela.sympy import (
    Abs, E, Heaviside, Limit, Mod, Piecewise, Rational, Symbol, acot, atan, ceiling, cos, exp,
    floor, gamma, limit, log, oo, pi, sign, sin, sqrt, zeta)
from sympy_bela.calculus.accumulationbounds import AccumBounds

x = Symbol("x")


@pytest.mark.parametrize("argument, side", [
    (log(x)/x, -1), (log(x)/x**2, -1), (log(x)/sqrt(x), -1), (log(x)**2/x**2, 1),
    (log(sin(x))/x, -1), (exp(1/x)*sin(x), 1)])
def test_atan_of_a_logarithm_or_exponential_beside_a_power(argument, side):
    assert limit(atan(argument), x, 0) == side*pi/2
    assert limit(acot(1/argument), x, 0) == side*pi/2
    assert limit(exp(atan(argument)), x, 0) == exp(side*pi/2)
    assert limit(x*atan(argument), x, 0) == 0


def test_rounding_of_values_between_integers():
    assert limit(floor(gamma(x)), x, 4, "-") == 5
    assert limit(floor(gamma(x)), x, 4) == 6
    assert limit(ceiling(zeta(x)), x, 2) == 2
    assert limit(floor(log(x) + sin(x)), x, 2, "-") == 1
    assert limit(floor(log(x) + sin(x)), x, 2) == 1


def test_bounded_factors():
    assert limit(Heaviside(sin(x))/x, x, oo) == 0
    assert limit(1 + sin(x)*Heaviside(cos(x))/x, x, oo) == 1
    assert limit(exp(-x)*Mod(x**2 - x, 2), x, oo) == 0
    assert limit(Mod(x**2 - x, 2), x, oo) == AccumBounds(0, 2)
    assert isinstance(limit(x*Heaviside(sin(x)), x, oo), Limit)


def test_branch_of_a_piecewise_inside_other_functions():
    q = Piecewise((x + 2, x > 0), (x - 5, x > -1), (3, True))
    assert limit(exp(q) - q, x, 1) == limit(exp(q) - q, x, 1, "-") == -3 + exp(3)
    assert limit(exp(q) - q, x, 0, "-") == 5 + exp(-5)
    constant = Piecewise((2, x > 0), (5, x > -1), (3, True))
    assert limit(exp(constant) - constant, x, 1) == -2 + exp(2)
    p = Piecewise((x, x < 1), (2 - x, x < 2), (0, True))
    assert limit(cos(p) - p, x, Rational(1, 2)) == cos(Rational(1, 2)) - Rational(1, 2)
    assert limit(cos(p) - p, x, 2) == 1


def test_sign_of_an_absolute_value():
    assert limit(cos(sign(Abs(x))), x, 0, "-") == cos(1)
    assert limit((1 + x)**(sign(Abs(x))/x), x, 0, "-") == E


def test_limits_that_stay_open():
    a = Symbol("a")
    for e, at in [(log(cos(x)) + x, oo), (floor(a + x), 0), (floor(a + x)/x, 0)]:
        assert isinstance(limit(e, x, at), Limit)
    assert limit(x*floor(a + x), x, 0) == 0


def test_argument_that_is_constant_but_not_written_so():
    assert limit(cos(floor((x - 2)/(2 - x))), x, oo) == cos(1)
    assert limit(floor(x) + Heaviside(sin(x)), x, oo) == oo
