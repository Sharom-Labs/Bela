"""The acot quadrature must not be replaced by the identically zero curve."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


@pytest.mark.parametrize("solve", [sr.dsolve, dsolve_native])
def test_acot_homogeneous_chart(solve):
    def problem(s):
        x = s.Symbol("x")
        y = s.Function("y")(x)
        v = y.diff(x)
        return x, y, x**2 * s.acot(y / x) + x * y * v - y**2

    x, y, ode = problem(sp)
    _, f, source = problem(sr)
    found = sp.sympify(sr.srepr(solve(source, f)))
    assert found.lhs != y
    residual = (found.lhs - found.rhs).diff(x)
    assert residual.has(y.diff(x))
    assert sp.simplify(residual * x**3 * sp.acot(y / x) - ode) == 0
