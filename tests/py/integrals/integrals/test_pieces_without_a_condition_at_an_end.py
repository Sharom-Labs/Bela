"""Pieces whose condition, such as ``x <= 1/x``, has no value at an end."""

import sympy_bela.sympy as s

x = s.Symbol("x")


def test_a_range_from_zero():
    # x up to 1, and 1/x from there
    assert s.simplify(s.integrate(s.Min(x, 1 / x), (x, 0, 3)) - s.Rational(1, 2) - s.log(3)) == 0


def test_a_condition_with_a_root():
    # 1/sqrt(x) up to 1, and 1 from there: 2 + 2, also where the integral stays.
    value = s.integrate(s.Max(1, 1 / s.sqrt(x)), (x, 0, 3))
    assert abs(s.N(value) - 4) < 1e-3
