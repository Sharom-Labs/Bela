"""Reversing the equation must preserve the quadratic coefficient (18006)."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


def problem(lib):
    x = lib.Symbol("x")
    y = lib.Function("y")(x)
    return x, y, (x**2 + y) * y.diff(x) - x * y + x


@pytest.mark.parametrize("native", [False, True])
def test_reverse_quadratic_separation(native):
    _, y, source = problem(sr)
    solver = dsolve_native if native else sr.dsolve
    found = solver(source, y)
    x, y, source = problem(sp)
    if not native:
        assert sp.__version__ == "1.14.0"
        assert sr.srepr(found) == sp.srepr(sp.dsolve(source, y))
    branches = sp.sympify(sr.srepr(found))
    assert len(branches) == 2 and branches[0] != branches[1]
    for eq in branches:
        assert eq.lhs == y
        z = eq.rhs
        assert sp.simplify(source.xreplace({y: z, y.diff(x): z.diff(x)})) == 0
