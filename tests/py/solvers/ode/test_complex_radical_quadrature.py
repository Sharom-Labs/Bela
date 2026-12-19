"""Retain the principal complex radical instead of squaring a Lambert W inverse."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


@pytest.mark.parametrize("native", [True, False])
def test_complex_radical_quadrature(native):
    x = sr.Symbol("x")
    y = sr.Function("y")(x)
    root = sr.sqrt(6 * y - x**3)
    ode = y.diff(x) + x**2 * (-2 * root + 1j) * (-0.5j)
    solve = dsolve_native if native else sr.dsolve
    result = sp.sympify(sr.srepr(solve(ode, y)))
    x = sp.Symbol("x")
    y = sp.Function("y")(x)
    root = sp.sqrt(6 * y - x**3)
    source = y.diff(x) + x**2 * (sp.I * root + sp.S.Half)
    (curve,) = [branch for branch in result if branch.lhs != y]
    (equilibrium,) = [branch for branch in result if branch.lhs == y]
    assert (
        sp.cancel((1 + sp.I * root) * (curve.lhs - curve.rhs).diff(x) - 3 * source) == 0
    )
    body = equilibrium.rhs
    assert sp.simplify(source.xreplace({y: body, y.diff(x): body.diff(x)})) == 0
