"""An equation that is a polynomial in `exp(x)` or a tangent keeps all its roots."""

import pytest
from sympy_bela.sympy import (
    ConditionSet, CRootOf, E, FiniteSet, Interval, S, Symbol, cos, exp, expand, log, pi, sin, solveset,
)

x = Symbol("x")


def real_root(f, low, high):
    """The root of the increasing `f` between `low` and `high`, by bisection."""
    for _ in range(60):
        middle = (low + high) / 2
        if f(middle) < 0:
            low = middle
        else:
            high = middle
    return low


@pytest.mark.parametrize(
    "equation, base, degree",
    [
        (exp(5 * x) - exp(x) - 1, 2.718281828459045, 5),
        (exp(6 * x) - exp(x) - 1, 2.718281828459045, 6),
        (32**x - 2**x - 1, 2.0, 5),
    ],
)
def test_real_root_without_radicals(equation, base, degree):
    # For t = base**x > 1, t**degree - t - 1 grows from -1; there is one root,
    # and none for 0 < t <= 1.
    expected = real_root(lambda v: base ** (degree * v) - base**v - 1, 0.0, 1.0)
    (root,) = solveset(equation, x, S.Reals)
    assert abs(float(root) - expected) < 1e-12
    assert solveset(equation, x, Interval(-5, -1)) is S.EmptySet


def test_complex_solutions_are_not_denied():
    assert solveset(exp(5 * x) - exp(x) - 1, x) is not S.EmptySet


@pytest.mark.parametrize("constant", [E, Symbol("a")])
def test_undecided_roots_leave_the_equation_unsolved(constant):
    result = solveset(exp(5 * x) - exp(x) - constant, x, S.Reals)
    assert result is not S.EmptySet
    assert result.has(ConditionSet)


def test_solution_at_the_pole_of_the_half_angle_tangent():
    # cos(pi) = -1, and sin(x)**5 - sin(x) - 3 is at most -2 for real x.
    equation = expand((1 + cos(x)) * (sin(x) ** 5 - sin(x) - 3))
    solutions = solveset(equation, x, S.Reals)
    assert pi in solutions
    assert 3 * pi in solutions
    assert 0 not in solutions


def test_solutions_at_both_ends_of_the_half_angle_tangent():
    solutions = solveset(cos(x) ** 5 + sin(x) ** 3 + 1, x, S.Reals)
    assert pi in solutions
    assert 3 * pi / 2 in solutions
    assert 0 not in solutions


def test_values_of_the_function_outside_the_interval_of_the_symbol():
    # (2*cos(x) + 1)*(cos(x) - 1): the cosine is -1/2 or 1.
    solutions = solveset(2 * cos(x) ** 2 - cos(x) - 1, x, Interval(0, 10))
    assert solutions == FiniteSet(0, 2 * pi / 3, 4 * pi / 3, 2 * pi, 8 * pi / 3)


def test_constant_that_is_zero_in_another_form():
    assert solveset(log(6) - log(2) - log(3), x, S.Reals) == S.Reals
    assert solveset(log(6) - log(2) - 1, x, S.Reals) is S.EmptySet


def test_polynomial_in_a_logarithm():
    # The real root t of t**5 - t - 1 gives x = exp(t).
    solution = exp(CRootOf(x**5 - x - 1, 0))
    assert solution in solveset(log(x) ** 5 - log(x) - 1, x, S.Reals)


@pytest.mark.parametrize("degree, domain", [(501, S.Reals), (51, S.Complexes)])
def test_degree_past_the_work_limit_is_left_unsolved(degree, domain):
    # There are solutions: t**degree - t - 1 changes sign between t = 1 and 2.
    result = solveset(exp(degree * x) - exp(x) - 1, x, domain)
    assert result is not S.EmptySet
    assert result.has(ConditionSet)
