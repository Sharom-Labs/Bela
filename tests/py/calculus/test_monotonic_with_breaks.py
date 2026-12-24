"""Monotonicity of functions with a jump, a corner, or a vertical tangent."""

import pytest
from sympy_bela.sympy import (
    Abs,
    Heaviside,
    Interval,
    Max,
    Piecewise,
    Rational,
    S,
    Symbol,
    acot,
    asin,
    exp,
    floor,
    is_decreasing,
    is_increasing,
    is_monotonic,
    is_strictly_increasing,
    log,
    sign,
    sqrt,
)

x = Symbol("x")
R = S.Reals


@pytest.mark.parametrize(
    ("e", "interval"),
    [
        (sqrt(x**2), R),
        (Piecewise((x, x < 0), (-x, True)), R),
        (Piecewise((x, x < 0), (x - 5, True)), R),
        (acot(x), R),
        (Heaviside(x) - x, R),
        ((x**2) ** Rational(1, 3), Interval(-1, 1)),
        (Abs(x - 1), Interval(0, 3)),
        (Piecewise((0, x <= 0), (1 - x, True)), Interval(0, 1)),
        (x - 3 * sign(x), R),
    ],
)
def test_not_monotonic(e, interval):
    assert is_monotonic(e, interval) is not True
    assert is_increasing(e, interval) is not True
    assert is_decreasing(e, interval) is not True


@pytest.mark.parametrize(
    ("e", "interval"),
    [
        (Piecewise((x, x < 0), (2 * x, True)), R),
        (Piecewise((x, x < 0), (x + 5, True)), R),
        (sign(x), R),
        (x + sign(x), R),
        (Heaviside(x) + x, R),
        (Abs(x) + 2 * x, R),
        (Abs(x), Interval(0, 3)),
        (Max(x, 1), R),
        (Piecewise((-1, x <= 0), (x, True)), Interval(0, 1)),
    ],
)
def test_increasing(e, interval):
    assert is_increasing(e, interval) is True
    assert is_monotonic(e, interval) is True
    assert is_decreasing(-e, interval) is True
    assert is_decreasing(e, interval) is not True


def test_real_on_the_interval_only():
    assert is_decreasing(1 / log(log(x)), Interval(22, S.Infinity)) is True
    assert is_increasing(log(-log(-x)), Interval.open(-1, 0)) is True
    assert is_increasing(asin(sqrt(x)), Interval(0, Rational(1, 2))) is True


def test_strict():
    assert is_strictly_increasing(x + sign(x), R) is True
    assert is_strictly_increasing(sign(x), R) is not True


def test_smooth_functions_are_unchanged():
    assert is_monotonic(x**3 - 3 * x**2 + 4 * x, R) is True
    assert is_monotonic(-(x**2), R) is False
    assert is_monotonic(exp(x), R) is True
    assert is_monotonic(log(x), Interval.open(0, 5)) is True
    assert is_monotonic(asin(x), Interval.open(-1, 1)) is True
    assert is_monotonic(floor(x) - x, R) is not True
