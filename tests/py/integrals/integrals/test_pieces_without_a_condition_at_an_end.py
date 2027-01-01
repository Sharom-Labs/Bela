"""Pieces whose condition, such as ``x <= 1/x``, has no value at an end."""

import pytest
import sympy_bela.sympy as s

x = s.Symbol("x")


@pytest.mark.parametrize(
    "f, expected",
    [
        # x up to 1, and 1/x from there
        (s.Min(x, 1 / x), s.Rational(1, 2) + s.log(3)),
        # 1/sqrt(x) up to 1, and 1 from there
        (s.Max(1, 1 / s.sqrt(x)), s.Integer(4)),
    ],
)
def test_a_range_from_zero(f, expected):
    assert s.simplify(s.integrate(f, (x, 0, 3)) - expected) == 0
