"""Limits of functions that jump, inside other functions."""

import pytest

from sympy_bela.sympy import (
    Abs, E, Heaviside, Limit, Mod, Piecewise, Rational, Symbol, acot, atan, ceiling, cos, coth, erf, exp,
    floor, frac, gamma, limit, log, nan, oo, pi, sign, sin, sqrt, tanh, zeta)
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


def test_bounded_powers_and_functions():
    n = Symbol("n", integer=True, positive=True)
    y = Symbol("y", positive=True)
    for e, var in [((1 + Heaviside(sin(n)))**n/n, n), ((1 + Heaviside(sin(y)))**floor(y)/y, y),
                   (sign(sin(x))*exp(sin(x)), x), (Heaviside(sin(x), x)/x, x)]:
        assert isinstance(limit(e, var, oo), Limit)
    for e, var in [((1 + Heaviside(sin(n)))**3/n, n), (Heaviside(sin(y))**y/y, y),
                   ((1 + Heaviside(sin(y)))**sin(y)/y, y), (sign(sin(x))*exp(sin(x))/x, x),
                   (sign(sin(x))/(floor(x) + 1), x), (sqrt(1 - sign(sin(x)))/x, x)]:
        assert limit(e, var, oo) == 0
    assert limit(x*sign(sin(1/x))*exp(sin(1/x)), x, 0) == 0
    assert limit(x + Heaviside(sin(x))*exp(cos(x)), x, oo) == oo
    assert limit(x*exp(Heaviside(sin(x))), x, oo) == oo
    assert limit(exp(y) + frac(3*sin(y))**(2*y), y, oo) == oo
    assert limit((1 + Heaviside(cos(1/x)))**x, x, 0) == 1


def test_remainders_of_a_free_symbol():
    b = Symbol("b")
    r = Symbol("r", real=True)
    for e, at in [(Mod(x, b)/x, oo), (frac(b*x)/x, oo), (Mod(b, x), 0)]:
        assert isinstance(limit(e, x, at), Limit)
    assert limit(Mod(r, x), x, 0) == 0
    assert limit(Mod(x, r), x, oo) == r*AccumBounds(0, 1)
    assert limit(floor(r*x), x, oo) == oo*sign(r)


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


def test_bounds_of_powers_that_pass_zero():
    unit, wave = frac(x)**(1/x), (cos(x) + 1)**x
    assert limit(unit, x, oo) == AccumBounds(0, 1)
    assert limit(2*unit + 1, x, oo) == AccumBounds(1, 3)
    assert limit(wave, x, oo) == limit(((sin(x) + 1)/2)**x, x, oo) == AccumBounds(0, oo)
    assert limit(2**(-x)*(sin(x) + 1)**x, x, oo) == AccumBounds(0, oo)
    assert limit(frac(3*sin(1/x))**floor(x), x, 0) == 1
    assert limit(log(sin(x) + 1), x, oo) == AccumBounds(-oo, log(2))
    for e, at in [(wave + x, oo), (2*wave + 1, oo), (ceiling(sin(1/x))**x, 0),
                  (log(cos(1/x)) + 1/x, 0), ((sin(1/x) - 1)**cos(1/x)/x, 0)]:
        assert isinstance(limit(e, x, at), Limit)
    assert limit(x, x, nan) is nan


@pytest.mark.parametrize("function, left", [
    (tanh(1/x), -1), (coth(1/x), -1), (erf(1/x), -1), (1/(1 + exp(1/x)), 1),
    (tanh(1/x**3), -1), (tanh(-1/x), 1)])
def test_functions_of_a_step_at_a_pole(function, left):
    right = 0 if left == 1 and function.has(exp) else -left
    for value, side in [(left, "-"), (right, "+")]:
        assert limit(function, x, 0, side) == value
        assert limit(exp(function), x, 0, side) == exp(value)
        assert limit((3 + function)**(1 + x), x, 0, side) == 3 + value
        assert limit(function*exp(function) + x**2, x, 0, side) == value*exp(value)


def test_limits_that_are_not_found_are_returned():
    for e, at in [(sin(-x)**exp(sin(1/x)), 0), ((x + 1)**frac(x), oo)]:
        assert isinstance(limit(e, x, at), Limit)
    assert isinstance(limit(floor(x**Rational(1, 3) + frac(x)), x, 0, "-"), Limit)
    for e in [Mod(Abs(x), 2)**log(exp(x) - 1), (x + 1)**Mod(x, 3)]:
        assert isinstance(limit(e, x, oo), Limit)
    assert limit(Mod(x, 2)/log(x), x, oo) == 0
    assert limit(atan(3*acot(-1/x)), x, oo) == -atan(3*pi/2)
    assert limit(1 + Mod(x*exp(1/x), 2), x, oo) == AccumBounds(1, 3)
