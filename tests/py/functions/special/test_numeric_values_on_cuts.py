"""Numerical values at exact arguments that lie on a branch cut, or where a
series diverges."""

import pytest

from sympy_bela.sympy import (
    Ei, I, N, Rational, asin, atan, besselk, elliptic_f, exp, expint, hyper, im, log, oo, pi, polylog, re, sqrt,
    uppergamma, zeta,
)
from sympy_bela.sympy.abc import x


@pytest.mark.parametrize("digits", [3, 15, 30])
def test_an_argument_that_is_real_in_disguise(digits):
    z = -I * exp(I * asin(Rational(38, 11)))
    plain = (Rational(38, 11) + sqrt(Rational(38, 11) ** 2 - 1)).evalf(50)
    value, expected = N(polylog(2, z), digits), N(polylog(2, plain), digits)
    assert abs(value - expected) < 10 ** (2 - digits)
    assert im(value) < 0


def test_exponentials_of_inverse_functions():
    assert abs(N(exp(I * atan(Rational(3, 4))) - Rational(4, 5) - 3 * I / 5, 15)) < 1e-15
    assert abs(re(N(exp(I * asin(Rational(-38, 11))), 15))) < 1e-15


@pytest.mark.parametrize(
    "tops, bottom, value",
    [
        ((Rational(6, 23), 1), Rational(29, 23), oo),
        ((Rational(6, 23), 2), Rational(29, 23), oo),
        ((1, 1), 2, oo),
        ((-Rational(1, 2), 2), 1, -oo),
        ((-Rational(3, 2), 2), -Rational(3, 4), -oo),
    ],
)
@pytest.mark.timeout(20)
def test_a_divergent_series_at_one(tops, bottom, value):
    assert N(hyper(tops, (bottom,), 1), 15) == value
    # The sign is that of the function beside the point.
    near = N(hyper(tops, (bottom,), 1 - Rational(1, 10**6)), 15)
    assert (near > 0) == (value > 0)


@pytest.mark.parametrize(
    "f",
    [
        lambda z: polylog(3, z),
        lambda z: expint(2, -z),
        lambda z: uppergamma(Rational(1, 3), -z),
        lambda z: besselk(0, -z),
        lambda z: elliptic_f(z, 2),
        lambda z: log(polylog(2, z)),
        lambda z: Ei(-z),
    ],
)
def test_functions_use_the_value_on_the_cut(f):
    z = -I * exp(I * asin(Rational(38, 11)))
    plain = (Rational(38, 11) + sqrt(Rational(38, 11) ** 2 - 1)).evalf(30)
    value, expected = N(f(z), 15), N(f(plain), 15)
    assert abs(value - expected) < 1e-12 * abs(expected)


def test_an_order_and_an_algebraic_argument():
    nested = sqrt(2) + sqrt(3) - sqrt(5 + 2 * sqrt(6)) + 1
    assert polylog(0, nested) == zeta(0)
    assert polylog(x, nested) == zeta(x)
    assert polylog(-1, sqrt(2)).equals(sqrt(2) / (1 - sqrt(2)) ** 2)


@pytest.mark.parametrize("digits", [5, 15, 16, 20, 30, 50])
@pytest.mark.parametrize("f", [lambda z: polylog(2, z), lambda z: expint(2, -z), lambda z: log(-z)])
def test_an_unknown_side_of_the_cut_leaves_no_digit(f, digits):
    # Real, but no proof of it is known: rounding would choose the side.
    value = N(f(-I * exp(I * asin(pi))), digits)
    assert im(value)._prec == 1


def test_a_number_beside_the_cut_keeps_its_digits():
    above, below = (N(polylog(2, 6 + sign * I / 10**8), 15) for sign in (1, -1))
    assert im(above) > 5 and im(below) < -5
    assert im(above)._prec > 50
