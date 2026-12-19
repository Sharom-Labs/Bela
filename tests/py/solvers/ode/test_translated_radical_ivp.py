"""Join the signed translated radical to its zero equilibrium at the IVP anchor."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


def problem(lib):
    x = lib.Symbol("x")
    y = lib.Function("y")(x)
    return x, y, y.diff(x) + x / 2 - lib.sqrt(x * x + 4 * y) / 2


@pytest.mark.parametrize("solve", [sr.dsolve, dsolve_native])
@pytest.mark.parametrize("anchor", [2, 6])
def test_translated_radical_ivp(solve, anchor):
    value = -(anchor**2) // 4
    x, y, ode = problem(sr)
    result = solve(ode, y, ics={y.subs(x, anchor): value})
    answer = sp.sympify(sr.srepr(result))
    x, y, ode = problem(sp)
    assert answer.lhs == y
    body = answer.rhs
    assert body.subs(x, anchor) == value
    assert body.diff(x).subs(x, anchor) == -anchor // 2
    assert body.subs(x, anchor + 1) == value - anchor // 2
    for point in (anchor - 1, anchor, anchor + 1):
        at = {y: body.subs(x, point), y.diff(x): body.diff(x).subs(x, point)}
        assert sp.simplify(ode.xreplace(at).subs(x, point)) == 0
