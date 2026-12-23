"""The derivative factors' zero curves must satisfy the unsplit ODE."""

import pytest
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


x = sr.Symbol("x")
y = sr.Function("y")(x)
EQUATION = -(x**2) - 2 * x * y * y.diff(x) + 4 * y**2 + 3 * y * y.diff(x) ** 2


@pytest.mark.parametrize("hint", ["default", "factorable"])
@pytest.mark.parametrize("solve", [dsolve_native, sr.dsolve])
def test_power_series_instead_of_the_false_equilibrium(solve, hint):
    solutions = solve(EQUATION, y, hint=hint)
    assert len(solutions) == 2
    for solution in solutions:
        value = solution.rhs.removeO().subs(sr.Symbol("C1"), -3)
        residual = EQUATION.subs(y, value).doit()
        # The error is of the order x**5.
        errors = [abs(residual.subs(x, sr.Rational(1, d)).evalf()) for d in (100, 200)]
        assert errors[0] < 1e-6 and errors[1] < errors[0] / 16


def test_native_factorable_keeps_true_equilibrium():
    x = sr.Symbol("x")
    y = sr.Function("y")(x)
    solve = dsolve_native
    assert sr.Eq(y, 0) in solve(y * (y.diff(x) - 1), y, hint="factorable")
