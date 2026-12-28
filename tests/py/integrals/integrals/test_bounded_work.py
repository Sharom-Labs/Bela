"""Integrands on which a method runs out of memory or fails on its own polynomials."""

import pytest

import sympy_bela.sympy as s
from sympy_bela.sympy.integrals.rationaltools import ratint

x, a, b, p, q, r = s.symbols("x a b p q r")


def assert_antiderivative(result, integrand, values):
    assert not result.has(s.Integral)
    point, h = s.Rational(13, 7), s.Rational(1, 10**10)
    at = result.subs(values)
    slope = (at.subs(x, point + h) - at.subs(x, point - h)) / (2 * h)
    difference = s.N(slope - integrand.subs(values).subs(x, point), 20)
    assert abs(difference) < 1e-12


@pytest.mark.parametrize("negative", [False, True])
def test_rational_function_with_five_parameters(negative):
    # The resultant over expressions filled the memory in a second.
    integrand = (p * x**3 + q * x + r) / ((x + 2) * (b * x**2 + a))
    values = {a: s.Rational(3, 5), b: s.Rational(4, 3), p: 2, q: -3, r: s.Rational(1, 3)}
    if negative:
        values[b] = -s.Rational(7, 4)
    assert_antiderivative(ratint(integrand, x), integrand, values)


@pytest.mark.parametrize("k", [s.S.Zero, s.log(2)])
def test_next_method_follows_a_polynomial_error(k):
    # 1/(x**3 + 2*x**2 + x) is no polynomial: the Risch algorithm raised.
    log = s.log(x)
    argument = (x**2 + x + k) * log + 3 if k else (x + 1) * log + 3
    numerator, denominator = s.fraction(
        s.together(s.diff(x + s.log(argument) - s.log(log), x))
    )
    integrand = s.expand(numerator) / s.expand(denominator)
    assert_antiderivative(s.integrate(integrand, x), integrand, {})
