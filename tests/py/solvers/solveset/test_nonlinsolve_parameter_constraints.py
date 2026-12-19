"""Independent equations can change a whole solution fiber."""

import sympy_bela.sympy as s
import pytest


@pytest.mark.parametrize("with_dependent_equation", [False, True])
@pytest.mark.parametrize("relational", [False, True])
def test_independent_unknown_constraint_is_not_discarded(
    with_dependent_equation, relational
):
    x, k = s.symbols("x k")
    condition = s.Eq(x, 0) if relational else x
    equations = [k - 2, condition] if with_dependent_equation else [condition]
    answer = s.nonlinsolve(equations, [k])
    at_zero = answer.subs(x, 0)
    assert at_zero.contains(s.Tuple(2)) is s.true
    assert at_zero.contains(s.Tuple(3)) is (s.false if with_dependent_equation else s.true)
    assert answer.subs(x, 1) == s.EmptySet


def test_specialized_parameter_can_admit_or_exclude_the_same_candidate():
    x, k = s.symbols("x k")
    equations = [x, k - 2]
    at_zero = s.nonlinsolve([eq.subs(x, 0) for eq in equations], [k])
    at_one = s.nonlinsolve([eq.subs(x, 1) for eq in equations], [k])
    assert at_zero == s.FiniteSet((2,))
    assert at_one == s.EmptySet


def test_independent_zero_fiber_keeps_the_original_pole():
    x, k = s.symbols("x k")
    answer = s.nonlinsolve([x, x / k], [k]).subs(x, 0)
    assert answer.contains(s.Tuple(1)) is s.true
    assert answer.contains(s.Tuple(0)) is s.false
