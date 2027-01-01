"""Limits with the logarithm of a root that comes to 1."""

import pytest
import sympy_bela.sympy as s

x = s.Symbol("x")
R = s.Rational


@pytest.mark.parametrize(
    ("argument", "slope"),
    [
        (s.sqrt((x - 3) ** 2) / 3, -R(1, 3)),
        (s.sqrt((x + 3) ** 2) / 3, R(1, 3)),
        (s.sqrt((x - 1) ** 2), -1),
        (((x - 3) ** 2) ** R(1, 4) / s.sqrt(3), -R(1, 6)),
    ],
)
@pytest.mark.parametrize("side", ["+", "-"])
def test_the_slope_at_the_zero(argument, slope, side):
    assert s.limit(s.log(argument) / x, x, 0, side) == slope


def test_the_same_at_infinity():
    assert s.limit(s.log(s.sqrt((1 / x - 3) ** 2) / 3) * x, x, s.oo) == -R(1, 3)
