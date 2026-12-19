"""The derivative factors' zero curves must satisfy the unsplit ODE."""

import pytest
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


@pytest.mark.parametrize("hint", ["default", "factorable"])
@pytest.mark.parametrize("native", [True, False])
def test_rejects_false_factorable_equilibrium(hint, native):
    x = sr.Symbol("x")
    y = sr.Function("y")(x)
    p = y.diff(x)
    original = -(x**2) - 2 * x * y * p + 4 * y**2 + 3 * y * p**2
    solve = dsolve_native if native else sr.dsolve
    with pytest.raises(NotImplementedError, match="factorable"):
        solve(original, y, hint=hint)


def test_native_factorable_keeps_true_equilibrium():
    x = sr.Symbol("x")
    y = sr.Function("y")(x)
    solve = dsolve_native
    assert sr.Eq(y, 0) in solve(y * (y.diff(x) - 1), y, hint="factorable")
