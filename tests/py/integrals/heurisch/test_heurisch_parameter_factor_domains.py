"""Exact algebraic dependencies in heuristic logarithmic bases."""

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.integrals.heurisch import heurisch


@pytest.mark.parametrize("precision", [5, 15, 30, 60])
def test_real_inexact_parameter_factors_use_exact_roots(precision):
    x = s.Symbol("x")
    p = s.Symbol("p", positive=True)
    coefficient = s.Float("2.0", precision)
    assert float(coefficient).as_integer_ratio() == (2, 1)
    expression = 1 / (x**2 + coefficient * p**2)
    actual = heurisch(expression, x)
    expected = s.sqrt(2) * s.atan(s.sqrt(2) * x / (2 * p)) / (2 * p)
    # Independently: with t=x/(sqrt(2)*p), this primitive's derivative is
    # [1/(2*p**2)]/[1+x**2/(2*p**2)] = 1/(x**2+2*p**2).
    assert actual == expected
    assert s.cancel(actual.diff(x) - expression) == 0
