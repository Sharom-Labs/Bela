"""Definite integrals with parameters hold for either sign of them.

The expected values are quadratures of the integrand by mpmath.
"""

import mpmath
import pytest
import sympy_bela.sympy as s

x, a, b = s.symbols("x a b")
r = s.Symbol("r", real=True)


def value(answer, at):
    return complex(answer.subs(at).evalf())


@pytest.mark.parametrize("end", [-10, -4, 2, 4, 9, 20])
def test_an_undeclared_end_beyond_jumps_of_the_antiderivative(end):
    answer = s.integrate(1 / (2 + s.cos(x)), (x, 0, a))
    points = mpmath.linspace(0, end, 9)
    wanted = mpmath.quad(lambda t: 1 / (2 + mpmath.cos(t)), points)
    assert abs(value(answer, {a: end}) - complex(wanted)) < 1e-9


def test_two_undeclared_ends():
    answer = s.integrate(1 / (2 + s.cos(x)), (x, a, b))
    wanted = mpmath.quad(lambda t: 1 / (2 + mpmath.cos(t)), mpmath.linspace(-5, 8, 9))
    assert abs(value(answer, {a: -5, b: 8}) - complex(wanted)) < 1e-9


def test_an_undeclared_parameter_beside_an_undeclared_end():
    answer = s.integrate(1 / (b + s.cos(x)), (x, 0, a))
    wanted = mpmath.quad(lambda t: 1 / (2 + mpmath.cos(t)), [0, 2, 4])
    assert abs(value(answer, {a: 4, b: 2}) - complex(wanted)) < 1e-9


def test_an_undeclared_end_has_the_plain_form():
    answer = s.integrate(1 / (2 + s.cos(x)), (x, 0, a))
    assert answer.has(s.floor) and not answer.has(s.Piecewise)


@pytest.mark.parametrize("rate", [-3, -s.Rational(1, 2), 0, 2])
@pytest.mark.parametrize("k", [a, r])
def test_a_removable_point_with_a_rate_of_either_sign(k, rate):
    answer = s.integrate((s.exp(k * x) - 1) / x, (x, 0, 1))
    wanted = mpmath.quad(lambda t: mpmath.expm1(float(rate) * t) / t, [0, 1])
    assert abs(value(answer, {k: rate}) - complex(wanted)) < 1e-9


def test_a_removable_point_with_a_complex_rate():
    answer = s.integrate((s.exp(a * x) - 1) / x, (x, 0, 1))
    wanted = mpmath.quad(lambda t: (mpmath.exp((-2 + 1j) * t) - 1) / t, [0, 1])
    assert abs(value(answer, {a: -2 + s.I}) - complex(wanted)) < 1e-9


@pytest.mark.parametrize("rate", [-2, 0, 1, 3])
def test_the_logarithm_of_a_turning_exponential(rate):
    answer = s.integrate(s.log(3 * s.exp(s.I * r * x)), (x, 0, 2))
    jumps = [mpmath.pi * n / abs(rate) for n in (1, 3) if rate]
    points = [0, *(p for p in jumps if p < 2), 2]
    wanted = mpmath.quad(lambda t: mpmath.log(3 * mpmath.expj(rate * t)), points)
    assert abs(value(answer, {r: rate}) - complex(wanted)) < 1e-9
