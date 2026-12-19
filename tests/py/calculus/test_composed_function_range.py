"""Successive domain images must not require infinite critical-point iteration."""

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.calculus.util import function_range


@pytest.mark.parametrize(
    "expression,domain,expected",
    [
        (s.sin(s.exp(s.Symbol("x"))), s.S.Reals, s.Interval(-1, 1)),
        (s.cos(s.exp(s.Symbol("x"))), s.S.Reals, s.Interval(-1, 1)),
        (
            s.sin(s.exp(s.Symbol("x"))),
            s.Interval.open(-s.oo, 0),
            s.Interval.open(0, s.sin(1)),
        ),
        (
            s.sin(s.exp(s.Symbol("x"))),
            s.Interval(-s.oo, 0),
            s.Interval.Lopen(0, s.sin(1)),
        ),
        (s.exp(s.sin(s.Symbol("x"))), s.S.Reals, s.Interval(1 / s.E, s.E)),
        (s.log(s.exp(s.Symbol("x"))), s.S.Reals, s.S.Reals),
        (s.sin(s.exp(s.Symbol("x"))), s.S.EmptySet, s.S.EmptySet),
        (s.sin(s.exp(s.Symbol("x"))), s.FiniteSet(0), s.FiniteSet(s.sin(1))),
    ],
)
def test_composed_range(expression, domain, expected):
    assert function_range(expression, s.Symbol("x"), domain) == expected
