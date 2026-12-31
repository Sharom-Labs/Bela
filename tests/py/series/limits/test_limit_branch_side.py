"""Limits along a branch cut: the side is that of a later term."""

import pytest
import sympy_bela.sympy as s
from mpmath import mp

x = s.Symbol("x")


def test_limits_through_fractional_series():
    e = s.exp(s.sqrt(x))
    for f, value in [
        ((1 / (e - 1) - 1 / s.sqrt(x) + s.Rational(1, 2)) / s.sqrt(x), "1/12"),
        (((e - 1) ** 2 - x - x * s.sqrt(x)) / x**2, "7/12"),
        ((1 / (1 + e) - s.Rational(1, 2) + s.sqrt(x) / 4) / x / s.sqrt(x), "1/48"),
        ((s.log(1 + e) - s.log(2) - s.sqrt(x) / 2 - x / 8) / x / s.sqrt(x), "0"),
    ]:
        assert s.limit(f, x, 0) == s.Rational(value)
