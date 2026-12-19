"""Actual regular Min/Max fuzz series left unfinished by SymPy PR #28562.

The pinned master still errors on the five primary inputs. Expectations here
come from exact local identities, not a substituted/shortened caller problem.
"""

import pytest
import sympy_bela.sympy as s


def test_original_chebyshev_variable_degree_near_one():
    # TSV1887: Max(2,x)=2 throughout a neighbourhood of the ORIGINAL point 1.
    x = s.Symbol("x")
    expression = s.chebyshevt(s.Max(2, x), x)
    assert s.series(expression, x, 1, 6) == 1 + 4 * (x - 1) + 2 * (x - 1) ** 2


@pytest.mark.parametrize(
    "function,expected", [(s.tan, "odd"), (s.cos, "even"), (s.atanh, "odd")]
)
def test_original_composed_nseries(function, expected):
    # TSV1889/1892/1894: unchanged nseries(x,0,3), including unknown x.
    x = s.Symbol("x")
    expression = function(s.Min(1, x))
    value = 1 - x**2 / 2 if expected == "even" else x
    assert expression.nseries(x, 0, 3) == value + s.O(x**3)


def test_original_tanh_series_order_four():
    # TSV1904: unchanged global series call, point0 and ORIGINAL order4.
    x = s.Symbol("x")
    assert s.series(s.tanh(s.Min(1, x)), x, 0, 4) == x - x**3 / 3 + s.O(x**4)


@pytest.mark.parametrize("function,right,left", [(s.Min, -1, 1), (s.Max, 1, -1)])
def test_crossing_branches_use_the_punctured_direction(function, right, left):
    x = s.Symbol("x", real=True)
    expression = function(x, -x)
    assert expression.as_leading_term(x, cdir=1) == right * x
    assert expression.as_leading_term(x, cdir=-1) == left * x
    assert expression.nseries(x, 0, 4, cdir=1) == right * x
    assert expression.nseries(x, 0, 4, cdir=-1) == left * x


@pytest.mark.parametrize("function,sign", [(s.Min, -1), (s.Max, 1)])
def test_equal_boundary_values_require_the_first_nonzero_difference(function, sign):
    x = s.Symbol("x", real=True)
    expression = function(1 + x**2, 1 - x**2)
    for direction in [1, -1]:
        assert expression.nseries(x, 0, 4, cdir=direction) == 1 + sign * x**2


def test_curved_crossing_not_just_linear_signs():
    x = s.Symbol("x", real=True)
    expression = s.Min(s.sin(x), x)
    assert expression.nseries(x, 0, 5, cdir=1) == x - x**3 / 6 + s.O(x**5)
    assert expression.nseries(x, 0, 5, cdir=-1) == x


@pytest.mark.parametrize("direction,slope", [("+", 0), ("-", 1)])
def test_taylor_series_declines_unresolved_parameter_at_a_minimum_tie(direction, slope):
    x, y = s.symbols("x y", real=True)
    expression = s.sin(s.Min(x, y))
    # At y=0, Min(x,0) is zero on the right and x on the left.
    # A generic Heaviside(0) coefficient would give a half slope on both sides.
    with pytest.raises(TypeError, match="cdir"):
        expression.series(x, 0, 2, dir=direction)
    specialized = expression.subs(y, 0).series(x, 0, 2, dir=direction)
    assert specialized.removeO().coeff(x) == slope


def test_archived_tangent_series_does_not_invent_a_linear_term():
    x, y = s.symbols("x y")
    pole = -(6 + s.sqrt(x)) / x**2
    expression = s.tan(-s.Min(x, y)) + pole
    with pytest.raises(TypeError, match="cdir"):
        expression.series(x, 0, 2)
    assert expression.subs(y, 0).series(x, 0, 2).removeO() == pole.expand()


def test_fixed_positive_parameter_is_not_a_new_function_domain():
    x = s.Symbol("x")
    a = s.Symbol("a", positive=True)
    assert s.Min(a, x).nseries(x, 0, 3) == x
    assert s.Max(a, x).nseries(x, 0, 3) == a
