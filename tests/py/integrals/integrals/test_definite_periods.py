"""Definite integrals over quarters and halves of a period: exponentials of a
sine or cosine, and integrands with a symmetry about the middle."""

import mpmath
import pytest
from sympy_bela.sympy import (
    Integral, Rational, besseli, besselj, cos, cosh, exp, integrate, lambdify, pi, sin, symbols)

x = symbols("x")
k = symbols("k", positive=True)


def assert_value(f, high):
    found = integrate(f, (x, 0, high))
    assert not found.has(Integral)
    to = mpmath.mpf(Rational(high / pi).p) / Rational(high / pi).q * mpmath.pi
    wanted = mpmath.quad(lambdify(x, f, "mpmath"), mpmath.linspace(0, to, 5))
    assert abs(complex(found.evalf()) - complex(wanted)) < 1e-9


def test_known_values():
    assert integrate(exp(cos(x)), (x, 0, pi)) == pi * besseli(0, 1)
    assert integrate(x * sin(x) / (1 + cos(x) ** 2), (x, 0, pi)) == pi**2 / 4


@pytest.mark.parametrize("f, high", [
    (exp(cos(2 * x)), pi),
    (exp(-3 * cos(x)), 2 * pi),
    (exp(cos(x)) * cos(3 * x), pi),
    (exp(cos(x)) * sin(x) ** 4 * cos(x), pi),
    (cosh(2 * cos(x)) * sin(x) ** 2, pi),
    (cos(2 * cos(x)), pi / 2),
    (x * exp(cos(x)), 2 * pi),
    (x / (2 + sin(x)), pi),
    (x * sin(x) / (3 + cos(x) ** 2), pi),
    (x * sin(x) ** 3, pi),
], ids=str)
def test_against_quadrature(f, high):
    assert_value(f, high)


def test_a_positive_rate():
    found = integrate(exp(k * cos(x)), (x, 0, pi))
    assert (found - pi * besseli(0, k)).subs(k, Rational(3, 2)).evalf() == 0
    found = integrate(cos(k * sin(x)), (x, 0, pi))
    assert not found.has(Integral)
    assert abs((found - pi * besselj(0, k)).subs(k, Rational(3, 2)).evalf()) < 1e-12


def test_no_value_without_the_symmetry():
    # `x*g(x)` is `pi/2*g(x)` in the mean only for `g(pi - x) = g(x)`.
    f = x * sin(x) / (2 + cos(x))
    found = integrate(f, (x, 0, pi))
    wanted = mpmath.quad(lambdify(x, f, "mpmath"), [0, mpmath.pi])
    assert found.has(Integral) or abs(complex(found.evalf()) - complex(wanted)) < 1e-9


@pytest.mark.parametrize("f, high", [
    ((x - pi / 2) / cos(x) ** 2, pi),
    ((x - pi) / sin(x) ** 2, 2 * pi),
    ((x - pi / 2) / sin(x), pi),
    (exp(cos(x)) / cos(x), pi),
], ids=str)
def test_no_number_for_a_divergent_integral(f, high):
    # Each is odd about a point or a quarter of the period, where parts cancel.
    assert not integrate(f, (x, 0, high)).is_finite
