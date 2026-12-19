"""The algebraic slopes of y=2*y'+sqrt(1+y'**2) need the original sign."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


def problem(lib):
    x = lib.Symbol("x")
    y = lib.Function("y")(x)
    p = y.diff(x)
    return x, y, y - 2 * p - lib.sqrt(1 + p**2)


@pytest.mark.parametrize("solve", [sr.dsolve, dsolve_native])
def test_affine_radical_slope(solve):
    _, y, ode = problem(sr)
    answer = sp.sympify(sr.srepr(solve(ode, y)))
    x, y, ode = problem(sp)
    assert sp.Eq(y, 1) in answer
    assert ode.xreplace({y: sp.S.One, y.diff(x): sp.S.Zero}) == 0
    curves = [eq for eq in answer if eq.lhs != y]
    assert len(curves) == 2
    z = sp.Symbol("z")
    for point in (0, 2, -2):
        regular = []
        for eq in curves:
            assert isinstance(eq.lhs, sp.Piecewise)
            ((body, guard),) = eq.lhs.args
            if guard.xreplace({y: sp.Integer(point)}) != sp.true:
                continue
            primitive = body.xreplace({y: z}) - eq.rhs
            slope = sp.simplify((-primitive.diff(x) / primitive.diff(z)).subs(z, point))
            regular.append(slope)
            assert (
                sp.simplify(ode.xreplace({y: sp.Integer(point), y.diff(x): slope})) == 0
            )
        assert len(regular) == 1
