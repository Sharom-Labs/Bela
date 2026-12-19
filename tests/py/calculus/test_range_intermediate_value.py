"""Endpoint limits prove full real images only on intervals of continuity."""

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.calculus.util import function_range

x = s.Symbol("x")


@pytest.mark.parametrize(
    "expression",
    [x + s.sin(x), -x + s.sin(x), x + 1 / (x**2 + 1), s.tan(x)],
)
def test_opposite_infinite_endpoint_limits(expression):
    assert function_range(expression, x, s.S.Reals) == s.S.Reals


def test_pole_does_not_connect_disjoint_images():
    # Global limits span the reals, but the function is not continuous across 0.
    assert function_range(x + 1 / x, x, s.S.Reals) == s.Union(
        s.Interval(-s.oo, -2), s.Interval(2, s.oo)
    )


def test_equal_infinite_limits_do_not_prove_full_range():
    assert function_range(x**2, x, s.S.Reals) == s.Interval(0, s.oo)


def test_finite_endpoints_still_require_stationary_points():
    assert function_range(x**2, x, s.Interval(-2, 1)) == s.Interval(0, 4)
