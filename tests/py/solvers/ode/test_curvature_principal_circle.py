"""The curvature equation selects the signed circular arc (19789)."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


@pytest.mark.parametrize("native", [True, False])
def test_curvature_principal_circle(native):
    x, m = sr.symbols("x m")
    y = sr.Function("y")(x)
    p = y.diff(x)
    ode = m * y.diff(x, 2) / sr.sqrt(1 + p**2) + p**2 + 1
    solve = dsolve_native if native else sr.dsolve
    result = sp.sympify(sr.srepr(solve(ode, y)))
    x, m, c1, c2 = sp.symbols("x m C1 C2")
    assert isinstance(result, sp.Equality)
    assert result.lhs == sp.Function("y")(x)
    for metric in (1, -1):
        body = result.rhs.subs({m: metric, c1: 0, c2: 0})
        for point in (0, sp.S.Half):
            p = body.diff(x).subs(x, point)
            a = body.diff(x, 2).subs(x, point)
            assert sp.simplify(metric * a / sp.sqrt(1 + p**2) + p**2 + 1) == 0
    body = result.rhs.subs({m: 1, c1: 0, c2: 0})
    assert body.subs(x, 2) is sp.nan
