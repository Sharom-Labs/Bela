"""Master #28105: Bland's phase-one rule must include zero RHS rows."""

import pytest
from sympy_bela.sympy import Eq, S, symbols
from sympy_bela.sympy.solvers.simplex import (
    InfeasibleLPError,
    UnboundedLPError,
    linprog,
    lpmax,
    lpmin,
)


def test_infeasible_degenerate_phase_one():
    s, t = symbols("s t")
    with pytest.raises(InfeasibleLPError):
        lpmin(5, [t >= 0, Eq(s + t, 1), s + 2 * t <= 0])


@pytest.mark.parametrize("objective", [[1], [1, 1]])
@pytest.mark.parametrize("bounds", [None, (0, None)])
def test_linprog_without_constraint_rows(objective, bounds):
    # PR #29369: no rows must also mean no RHS entries.
    assert linprog(objective, bounds=bounds) == (0, [S.Zero] * len(objective))


@pytest.mark.parametrize("bounds", [None, (0, None)])
def test_linprog_unconstrained_negative_objective(bounds):
    with pytest.raises(UnboundedLPError):
        linprog([-1], bounds=bounds)


def test_nonbasic_values_are_native_zero_singletons():
    x, y = symbols("x y")
    value, point = lpmax(0, [x >= 0, y >= 0])
    assert value == 0
    assert point[x] is S.Zero
    assert point[y] is S.Zero


@pytest.mark.parametrize("bounds", [(-3, 8), [(-3, 8)], {0: (-3, 8)}])
def test_linprog_negative_lower_bound(bounds):
    assert linprog([2], [[1]], [5], bounds=bounds) == (-6, [-3])


def test_linprog_negative_upper_bound_and_free_variable():
    # Minimize -x + y with x <= -2 and x + y = 1; x = -2 is optimal.
    optimum = linprog(
        [-1, 1], A_eq=[[1, 1]], b_eq=[1], bounds=[(None, -2), (None, None)]
    )
    assert optimum == (5, [-2, 3])
