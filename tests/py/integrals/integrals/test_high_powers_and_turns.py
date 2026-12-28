"""Answers that the work limits of the general methods used to cut off."""

import sympy_bela.sympy as s

x, z, t = s.symbols("x z t")


def is_antiderivative(answer, f):
    point = s.Rational(3, 11)
    difference = (answer.diff(x) - f).subs(x, point)
    return not answer.has(s.Integral) and abs(s.N(difference, 15, maxn=400)) < 1e-12


def test_high_power_times_exponential_and_sine():
    for f in (x**20 * s.exp(x) * s.sin(x), (x**15 - x) * s.exp(-x / 2) * s.cos(3 * x)):
        assert is_antiderivative(s.integrate(f, x), f)


def test_exponential_of_an_arcsine_past_its_cut():
    a, b = s.symbols("a b")
    answer = s.integrate((a + b * s.asin(x)) ** 2 / (a + b * x + x**2), x)
    assert answer.has(s.polylog) and not answer.has(s.Integral)


def test_a_loose_strip_is_no_error():
    loose = s.gamma(1 - z) * s.gamma(z + 1)
    assert s.inverse_mellin_transform(loose, z, t, (0, s.oo)) == t / (t + 1) ** 2
    root = s.gamma(s.Rational(1, 2) - z)
    assert s.inverse_mellin_transform(root, z, t, (0, 1)) == s.exp(-1 / t) / s.sqrt(t)
