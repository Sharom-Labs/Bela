"""Limits along a branch cut: the side is that of a later term."""

import pytest
import sympy_bela.sympy as s
from mpmath import mp

x = s.Symbol("x")


@pytest.mark.parametrize(
    ("f", "at", "value"),
    [
        (s.sqrt(-(x**2) - s.I * x) + s.I * x, s.oo, s.Rational(1, 2)),
        (s.sqrt(-(x**2) - s.I * x), s.oo, -s.oo * s.I),
        (s.sqrt(-(x**2) + s.I * x), s.oo, s.oo * s.I),
        (s.sqrt(-1 / x**2 - s.I / x) * x, 0, -s.I),
        (s.sqrt(-(x**2) - s.I * s.sqrt(x)) / x, s.oo, -s.I),
        (s.sqrt(-(x**2) - s.I * s.log(x)) / x, s.oo, -s.I),
        (s.log(-1 - s.I * s.exp(-1 / x) + x), 0, -s.I * s.pi),
        (s.log(-1 + s.I * s.exp(-1 / x) + x), 0, s.I * s.pi),
    ],
)
def test_side_of_the_cut(f, at, value):
    assert s.limit(f, x, at) == value


@pytest.mark.parametrize(
    "f",
    [
        s.log(-1 - s.I * x**3 + x),
        (-1 - x - s.I * x**2) ** s.Rational(1, 3),
        s.sqrt(-x - s.I * x**3) / s.sqrt(x),
        s.log(-2 - s.I * x * s.log(x)),
    ],
)
def test_against_a_value_nearby(f):
    with mp.workdps(40):
        near = s.lambdify(x, f, "mpmath")(mp.mpf(10) ** -10)
        assert abs(complex(s.N(s.limit(f, x, 0))) - near) < 1e-7


def test_waves_with_the_same_phase():
    for f in (
        s.cos(s.sqrt(x**2 + 1)) - s.cos(x),
        s.sin(s.log(x + 1)) - s.sin(s.log(x)),
        s.sin(x) * s.cos(x) - s.sin(2 * x) / 2,
        x - x * s.sin(x) ** 2 - x * s.cos(x) ** 2,
    ):
        assert s.limit(f, x, s.oo) == 0


def test_limits_through_fractional_series():
    e = s.exp(s.sqrt(x))
    for f, value in [
        ((1 / (e - 1) - 1 / s.sqrt(x) + s.Rational(1, 2)) / s.sqrt(x), "1/12"),
        (((e - 1) ** 2 - x - x * s.sqrt(x)) / x**2, "7/12"),
        ((1 / (1 + e) - s.Rational(1, 2) + s.sqrt(x) / 4) / x / s.sqrt(x), "1/48"),
        ((s.log(1 + e) - s.log(2) - s.sqrt(x) / 2 - x / 8) / x / s.sqrt(x), "0"),
    ]:
        assert s.limit(f, x, 0) == s.Rational(value)
