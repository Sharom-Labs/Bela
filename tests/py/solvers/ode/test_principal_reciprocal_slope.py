"""Do not discard the sign of the reciprocal slope integral (7326)."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


@pytest.mark.parametrize("native", [True, False])
def test_principal_reciprocal_slope(native):
    x, k = sr.symbols("x k")
    y = sr.Function("y")(x)
    ode = k - y.diff(x, 2) / (1 + y.diff(x)) ** sr.Rational(3, 2)
    solve = dsolve_native if native else sr.dsolve
    result = sp.sympify(sr.srepr(solve(ode, y)))
    x, k = sp.symbols("x k")
    c1, c2 = sp.symbols("C1 C2")
    branches = result if isinstance(result, list) else [result]
    bodies = [eq.rhs for eq in branches]
    moving = [body.subs({k: 1, c1: -2, c2: 0}) for body in bodies]
    (body,) = [candidate for candidate in moving if candidate.subs(x, 0).is_finite]
    p = body.diff(x).subs(x, 0)
    assert p != -1
    assert 1 - body.diff(x, 2).subs(x, 0) / (1 + p) ** sp.Rational(3, 2) == 0
    assert all(body.subs({k: 1, c1: 2, c2: 0}).subs(x, 0) is sp.nan for body in bodies)
    constant = [body.subs({k: 0, c1: 2, c2: 0}) for body in bodies]
    (line,) = [candidate for candidate in constant if candidate.subs(x, 0).is_finite]
    assert line.diff(x) == 2
    assert line.diff(x, 2) == 0
