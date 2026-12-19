"""Preserve the range of sin(sqrt(y)) in the separated primitive (17108)."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


def problem(lib):
    x = lib.Symbol("x")
    y = lib.Function("y")(x)
    w = lib.sqrt(y)
    ode = x * lib.sin(x**2) - lib.cos(w) * y.diff(x) / w
    return x, y, ode


@pytest.mark.parametrize("solve", [sr.dsolve, dsolve_native])
def test_radical_sine_quadrature(solve):
    _, y, ode = problem(sr)
    curve = sp.sympify(sr.srepr(solve(ode, y)))
    x, y, ode = problem(sp)
    assert isinstance(curve, sp.Equality) and curve.lhs == 2 * sp.sin(sp.sqrt(y))
    assert sp.simplify((curve.rhs - curve.lhs).diff(x) - ode) == 0
