"""Keep the sign of the radius after homogeneous reduction (16354)."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


def problem(lib):
    x = lib.Symbol("x")
    y = lib.Function("y")(x)
    r = lib.sqrt(x**4 + x**2 * y**2)
    return x, y, r, x * y * y.diff(x) - r - y**2


@pytest.mark.parametrize("solve", [sr.dsolve, dsolve_native])
def test_normalized_principal_radius(solve):
    _, y, _, ode = problem(sr)
    curve = sp.sympify(sr.srepr(solve(ode, y)))
    x, y, r, ode = problem(sp)
    assert isinstance(curve, sp.Equality) and curve.lhs != y
    assert sp.cancel(x * r * (curve.lhs - curve.rhs).diff(x) - ode) == 0
