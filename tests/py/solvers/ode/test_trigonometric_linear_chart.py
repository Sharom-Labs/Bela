"""A tangent-half-angle primitive must not change the ODE's forcing."""

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


@pytest.mark.parametrize("solve", [s.dsolve, dsolve_native])
def test_linear_first_order_sine_particular(solve):
    x = s.Symbol("x")
    y = s.Function("y")(x)
    ode = s.cos(x) * y.diff(x) + s.sin(x) * y - 1
    family = solve(ode, y)
    assert (
        s.trigsimp(s.expand(s.cos(x) * family.rhs.diff(x) + s.sin(x) * family.rhs)) == 1
    )
    assert solve(ode, y, ics={y.subs(x, 0): 0}) == s.Eq(y, s.sin(x))
