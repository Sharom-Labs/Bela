"""Use the same signed radical in both parts of the exact integrating factor."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


def equation(lib):
    x, a = lib.symbols("x a")
    y = lib.Function("y")(x)
    r = lib.sqrt(x**2 + a**2)
    return x, a, y, r * y.diff(x) + y + x - r


@pytest.mark.parametrize("solve", [sr.dsolve, dsolve_native])
def test_radical_linear_factor(solve):
    _, _, f, source = equation(sr)
    answer = sp.sympify(sr.srepr(solve(source, f)))
    x, a, y, ode = equation(sp)
    assert answer.lhs == y
    for parameter, point in [(1, 0), (-1, 0), (0, 1), (0, -1)]:
        for constant in (0, 2):
            body = answer.rhs.subs({a: parameter, sp.Symbol("C1"): constant})
            value = body.subs(x, point)
            slope = body.diff(x).subs(x, point)
            residual = ode.xreplace({y: value, y.diff(x): slope})
            assert sp.simplify(residual.subs({a: parameter, x: point})) == 0
