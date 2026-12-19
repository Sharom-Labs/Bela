"""The translated radical itself, not its square, fixes the slope."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


def problem(lib):
    x = lib.Symbol("x")
    y = lib.Function("y")(x)
    root = lib.sqrt(x**2 + 2 * y)
    return x, y, root, y.diff(x) + x + root


@pytest.mark.parametrize("solve", [sr.dsolve, dsolve_native])
def test_translated_root_equilibrium(solve):
    _, f, _, source = problem(sr)
    result = sp.sympify(sr.srepr(solve(source, f)))
    x, y, root, ode = problem(sp)
    branches = result if isinstance(result, list) else [result]
    (curve,) = [eq for eq in branches if eq.lhs == root]
    (equilibrium,) = [eq for eq in branches if eq.lhs == y]
    assert sp.simplify((curve.lhs - curve.rhs).diff(x) * root - ode) == 0
    value = equilibrium.rhs
    assert ode.xreplace({y: value, y.diff(x): value.diff(x)}).simplify() == 0
