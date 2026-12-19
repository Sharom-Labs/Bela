"""The signed radical must survive the homogeneous Lambert inversion."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


@pytest.mark.parametrize("solve", [sr.dsolve, dsolve_native])
@pytest.mark.parametrize("multiplier, sign", [(-2, 1), (-2, -1), (3, -1)])
def test_homogeneous_radical_retains_principal_root(solve, multiplier, sign):
    def equation(lib):
        x = lib.Symbol("x")
        y = lib.Function("y")(x)
        root = lib.sqrt(x * y)
        return x, y, root, sign * ((x + multiplier * root) * y.diff(x) - y)

    _, f, _, source = equation(sr)
    results = [sp.sympify(sr.srepr(branch)) for branch in solve(source, f)]
    x, y, root, ode = equation(sp)
    assert sp.Eq(y, 0) in results
    assert ode.xreplace({y: sp.S.Zero, y.diff(x): sp.S.Zero}) == 0
    (curve,) = [branch for branch in results if branch.lhs != y]
    assert (
        sp.cancel((curve.lhs - curve.rhs).diff(x) * sign * multiplier * root * y - ode)
        == 0
    )
