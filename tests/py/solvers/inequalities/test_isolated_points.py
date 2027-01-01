"""A root has a value where its radicand is 0, also away from its other points."""

import pytest
from sympy_bela.sympy import FiniteSet, Interval, S, Symbol, Union, oo, solveset, sqrt

x = Symbol("x")


@pytest.mark.parametrize(
    "inequality, expected",
    [
        # At 0 both sides are 0; for other x < 1 the root is imaginary.
        (sqrt(x) * sqrt(x - 1) >= 0, Union(FiniteSet(0), Interval(1, oo))),
        (sqrt(x**2 * (x - 1)) >= 0, Union(FiniteSet(0), Interval(1, oo))),
        (sqrt(x**2 * (x - 1)) > 0, Interval.open(1, oo)),
        (x * sqrt(x - 1) + 1 > 0, Union(FiniteSet(0), Interval(1, oo))),
        (x * (x + 1) * sqrt(x - 1) <= 0, FiniteSet(-1, 0, 1)),
        (sqrt(x - 1) >= 0, Interval(1, oo)),
    ],
)
def test_isolated_points(inequality, expected):
    assert solveset(inequality, x, S.Reals) == expected
