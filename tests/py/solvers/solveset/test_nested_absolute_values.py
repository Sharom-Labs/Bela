"""`solveset` over the reals with an absolute value inside another function."""

import itertools

from sympy_bela.sympy import (
    Abs,
    FiniteSet,
    Interval,
    S,
    acos,
    cos,
    solve_univariate_inequality,
    solveset,
    symbols,
)

x, a = symbols("x a")
r = symbols("r", real=True)


def test_one_of_the_values_is_negative():
    assert solveset(Abs(Abs(x) - 1) - 5, x, S.Reals) == {-6, 6}
    assert solveset(Abs(Abs(Abs(x) - 1) - 5) - 2, x, S.Reals) == {-8, -4, 4, 8}
    assert solveset(Abs(Abs(x) + 3) - 1, x, S.Reals) == S.EmptySet


def test_inequalities():
    assert solveset(Abs(Abs(x) - 3) < 4, x, S.Reals) == Interval.open(-7, 7)
    condition = solve_univariate_inequality(Abs(Abs(r) - 3) < 4, r)
    assert condition.as_set() == Interval.open(-7, 7)


def test_every_solution_is_found():
    for m, n in itertools.product(range(-3, 4), range(4)):
        found = solveset(Abs(Abs(x) + m) - n, x, S.Reals)
        right = [k for k in range(-9, 10) if abs(abs(k) + m) == n]
        assert found == FiniteSet(*right), (m, n)


def test_an_undecided_value_has_its_own_condition():
    # Only the smaller of two values can be out of the range of acos.
    found = solveset(Abs(acos(x)) - a, x, S.Reals)
    assert found.subs(a, 1) == FiniteSet(cos(1))
    assert found.subs(a, -1) == S.EmptySet


def test_conditions_of_several_values():
    a, b = symbols("a b", real=True)
    found = solveset(Abs(Abs(x + 3) - a) - b, x, S.Reals)
    for m, n in itertools.product(range(-3, 5), range(4)):
        right = [k for k in range(-15, 15) if abs(abs(k + 3) - m) == n]
        assert found.subs({a: m, b: n}) == FiniteSet(*right), (m, n)
