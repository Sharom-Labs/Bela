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
