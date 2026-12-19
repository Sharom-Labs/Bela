"""Parameterize a Clairaut family by its slope, not its squared slope."""

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


@pytest.mark.parametrize("solve", [s.dsolve, dsolve_native])
@pytest.mark.parametrize("sign", [-1, 1])
def test_clairaut_principal_slope(solve, sign):
    x = s.Symbol("x")
    y = s.Function("y")(x)
    ode = y - x * y.diff(x) + sign * s.sqrt(y.diff(x))
    candidate = solve(ode, y)
    slope = candidate.rhs.diff(x)
    assert s.expand(candidate.rhs - x * slope + sign * s.sqrt(slope)) == 0
    assert slope.diff(x) == 0 and len(slope.free_symbols) == 1


@pytest.mark.parametrize("solve", [s.dsolve, dsolve_native])
def test_clairaut_squared_slope_keeps_the_principal_root(solve):
    x = s.Symbol("x")
    y = s.Function("y")(x)
    dy = y.diff(x)
    ode = y - x * dy - s.sqrt(dy**2)
    branch = solve(ode, y)
    assert branch.lhs == y
    slope = branch.rhs.diff(x)
    assert slope.diff(x) == 0 and len(slope.free_symbols) == 1
    assert s.expand(branch.rhs - x * slope - s.sqrt(slope**2)) == 0
