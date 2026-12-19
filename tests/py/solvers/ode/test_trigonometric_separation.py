"""The drift in the translated sine chart must survive separation (7506)."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


def problem(lib):
    x = lib.Symbol("x")
    y = lib.Function("y")(x)
    u = x + y
    return x, y, lib.cos(u) * y.diff(x) - lib.sin(u)


@pytest.mark.parametrize("native", [False, True])
def test_trigonometric_separation(native, stored_sympy_reference):
    _, y, ode = problem(sr)
    solve = dsolve_native if native else sr.dsolve
    result = solve(ode, y)
    x, y, ode = problem(sp)
    if not native:
        reference = stored_sympy_reference(
            "sympy.srepr(sympy.dsolve(ode, y))",
            {"ode": sp.srepr(ode), "y": sp.srepr(y)},
            lambda: sp.srepr(sp.dsolve(ode, y)),
        )
        assert sr.srepr(result) == reference
    eq = sp.sympify(sr.srepr(result))
    q = sp.tan(x + y)
    assert sp.cancel((eq.lhs - eq.rhs).diff(x) * (1 + q) + y.diff(x) - q) == 0
    z = sp.Symbol("z")
    f = (eq.lhs - eq.rhs).xreplace({y: z})
    at = {x: 0, z: sp.pi / 6}
    p = sp.simplify((-f.diff(x) / f.diff(z)).subs(at))
    assert sp.simplify(ode.xreplace({y: at[z], y.diff(x): p}).subs(x, 0)) == 0
