"""Periodically extending the inverse of atan admits false velocities."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


def problem(lib):
    x, a = lib.symbols("x a")
    y = lib.Function("y")(x)
    return x, a, y, y - x - a * lib.atan(y.diff(x))


@pytest.mark.parametrize("solve", [sr.dsolve, dsolve_native])
def test_principal_atan_velocity(solve):
    _, _, y, ode = problem(sr)
    found = sp.sympify(sr.srepr(solve(ode, y)))
    x, a, y, ode = problem(sp)
    assert sp.Eq(y, x + a * sp.pi / 4) in found
    (curve,) = [eq for eq in found if eq.lhs != y]
    ((body, guard),) = curve.lhs.args
    assert guard.subs({a: 1, x: 0}).xreplace({y.subs(x, 0): -5 * sp.pi / 4}) is sp.false
    z = sp.Symbol("z")
    for value in (0, sp.pi / 6, -sp.pi / 4 + sp.pi / 12):
        at = {x: 0, z: value, a: 1}
        assert guard.xreplace({y: z}).subs(at) is sp.true
        stage = body.xreplace({y: z})
        p = sp.simplify((-stage.diff(x) / stage.diff(z)).subs(at))
        assert sp.simplify(ode.xreplace({y: z, y.diff(x): p}).subs(at)) == 0
