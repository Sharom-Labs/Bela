"""Definite integrals of peaks and steps that a sum over the range misses."""

import math

import pytest
import sympy_bela.sympy as s

x = s.symbols("x")
R = s.Rational
ROOT = math.sqrt(math.pi)


@pytest.mark.parametrize(
    "f, a, b, value",
    [
        (s.exp(-((x - 50) ** 2)) + s.exp(-(x**2)), 0, s.oo, 1.5 * ROOT),
        (s.exp(-x) + s.exp(-100 * (x - 30) ** 2), 0, s.oo, 1 + ROOT / 10),
        (
            s.exp(-(10**10) * (x - R(3, 10)) ** 2) + x**3 * s.exp(-x),
            0,
            1,
            6 - 16 / math.e + ROOT / 10**5,
        ),
        (
            1 / (10**6 * (x - 40) ** 2 + 1) - s.exp(-x),
            0,
            s.oo,
            math.pi / 1000 - 1 - 1 / (4e7),
        ),
        (s.sech(x - R(1, 2)) ** 2, 0, 5, math.tanh(0.5) + math.tanh(4.5)),
    ],
)
def test_right_values_are_kept(f, a, b, value):
    answer = s.integrate(f, (x, a, b))
    assert not answer.has(s.Integral)
    assert abs(float(answer) - value) < 1e-9


def test_numerical_value_has_the_peak():
    f = s.exp(-(10**10) * (x - R(3, 10)) ** 2) + x**3 * s.exp(-x)
    value = 6 - 16 / math.e + ROOT / 10**5
    assert abs(float(s.N(s.Integral(f, (x, 0, 1)))) - value) < 1e-12


@pytest.mark.parametrize(
    "f, a, b, value",
    [
        (s.sqrt(1 + x) * s.sqrt(x**2 + 1), -1, 2, 5.02827446486957),
        (s.sqrt(x + 2) / s.sqrt(x**2 + 4), -1, 2, 2.09249869944786),
    ],
)
def test_elliptic_integrals_from_below_to_above_zero(f, a, b, value):
    answer = s.integrate(f, (x, a, b))
    assert not answer.has(s.Integral)
    assert abs(float(answer) - value) < 1e-9


def test_steep_step_stays_unevaluated():
    f = x / (s.exp((x - 5) * 40) + 1)
    assert s.integrate(f, (x, 0, 10)).has(s.Integral)


def test_divergent_real_integral_has_no_imaginary_part():
    assert s.integrate(1 / (x * (x**2 + 1)), (x, -s.oo, 0)) == -s.oo


def test_a_value_with_a_slow_sign_is_not_asked_for_it():
    assert s.integrate(s.log(1 + x) / x**2, (x, 1, s.oo)) == s.log(4)


def test_infinite_terms_that_cancel_stay_in_the_integral():
    f = (
        s.exp(-(10**4) * (x - R(9, 10)) ** 2)
        - 6 / (s.exp(30 * x - 480) + 1)
        + 1 / (x**2 + 4)
    )
    answer = s.integrate(f, (x, 0, s.oo))
    assert not answer.has(s.oo) or answer.func == s.Integral
