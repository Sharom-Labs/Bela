"""N of a divergent integral keeps it; integrable singularities have values."""

import pytest
from sympy_bela.sympy import (
    Abs,
    Integral,
    N,
    Rational,
    Symbol,
    acosh,
    cos,
    exp,
    log,
    oo,
    pi,
    sin,
    sqrt,
    tan,
)

y = Symbol("y")
R = Rational


@pytest.mark.parametrize(
    "f, lower, upper",
    [
        (1 / (y + 1), 1, -3),
        (1 / y**2, -1, 2),
        (1 / (y - sqrt(2)) ** 2, 0, 3),
        (tan(y), 0, 2),
        (1 / (y - R(1, 3)), 0, 1),
        (1 / y, 0, 1),
        (1 / Abs(y - pi), 3, 4),
        (1 / (y**3 - y - 1), 1, 2),
        (1 / (exp(y) - 2), 0, 1),
        (1 / log(y), R(1, 2), 2),
        (1 / (y * log(y)), 0, R(1, 2)),
        (1 / (1 - cos(y)), -1, 2),
        (1 / (y - cos(y)), 0, 1),
        (1 / sqrt(y), 1, oo),
        (exp(y), 0, oo),
        (exp(exp(y)), 0, oo),
    ],
    ids=str,
)
def test_divergent(f, lower, upper):
    integral = Integral(f, (y, lower, upper))
    assert N(integral) == integral
    assert N(2 + integral).has(Integral)


@pytest.mark.parametrize(
    "f, lower, upper, value",
    [
        (log(y + 1), -1, 1, 2 * log(2) - 2),
        (1 / sqrt(y), 0, 1, 2),
        (1 / sqrt(Abs(y)), -1, 1, 4),
        (1 / sqrt(Abs(y - R(1, 3))), 0, 1, 2 * sqrt(R(1, 3)) + 2 * sqrt(R(2, 3))),
        (1 / sqrt(Abs(y - sqrt(2))), 3, 0, -2 * sqrt(sqrt(2)) - 2 * sqrt(3 - sqrt(2))),
        (log(Abs(y - pi)), 0, 4, pi * log(pi) + (4 - pi) * log(4 - pi) - 4),
        (1 / sqrt(Abs(y**2 - 1)), 0, 2, pi / 2 + acosh(2)),
        (log(y) / sqrt(y), 0, 1, -4),
        (1 / (1 + y**2), -oo, oo, pi),
        (exp(-y), 0, oo, 1),
        (sin(y), -1, 1, 0),
    ],
    ids=str,
)
def test_convergent(f, lower, upper, value):
    got = N(Integral(f, (y, lower, upper)))
    assert not got.has(Integral)
    assert abs(got - N(value)) < 1e-13
