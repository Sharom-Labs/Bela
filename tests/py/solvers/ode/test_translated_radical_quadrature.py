"""The translated root must retain its orientation after separation."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


def equation(lib, shift):
    x = lib.Symbol("x")
    y = lib.Function("y")(x)
    w = lib.sqrt(2 * x + y + shift)
    return x, y, w, y.diff(x) - 2 * w


@pytest.mark.parametrize("solve", [sr.dsolve, dsolve_native])
@pytest.mark.parametrize("shift", [1, -3])
def test_translated_radical_quadrature(solve, shift):
    _, f, _, ode = equation(sr, shift)
    curve = sp.sympify(sr.srepr(solve(ode, f)))
    x, y, w, original = equation(sp, shift)
    assert isinstance(curve, sp.Equality) and curve.lhs != y
    assert sp.simplify(2 * (1 + w) * (curve.lhs - curve.rhs).diff(x) - original) == 0
