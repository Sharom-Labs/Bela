"""The integrating factor of the reversed ODE must be the signed secant."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


def problem(lib):
    x = lib.Symbol("x")
    y = lib.Function("y")(x)
    s, c = lib.sin(y), lib.cos(y)
    return x, y, (x - s * c) * s * y.diff(x) + c


@pytest.mark.parametrize("dialect", ["compat", "native"])
def test_reversed_trigonometric_linear_uses_signed_secant(dialect):
    _, y, ode = problem(sr)
    solve = sr.dsolve if dialect == "compat" else dsolve_native
    moving, equilibrium = sp.sympify(sr.srepr(solve(ode, y)))
    x, y, ode = problem(sp)
    cos = sp.cos(y)
    assert equilibrium == sp.Eq(cos, 0)
    assert sp.simplify(ode.xreplace({y.diff(x): 0}) - cos) == 0
    residual = ((moving.lhs - moving.rhs).diff(x) * cos**2 - ode).cancel()
    assert sp.trigsimp(residual) == 0
