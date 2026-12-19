"""A cubic trial at a zero anchor is valid only on its principal-power chart."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


@pytest.mark.parametrize("rate, anchor", [(2, 2), (3, 2), (6, 1)])
@pytest.mark.parametrize("solve", [sr.dsolve, dsolve_native])
def test_cubic_principal_ivp(solve, rate, anchor):
    x = sr.Symbol("x")
    y = sr.Function("y")
    f = y(x)
    ode = f.diff(x) - rate * f ** sr.Rational(2, 3)
    result = sp.sympify(sr.srepr(solve(ode, f, ics={y(anchor): 0})))
    branches = result if isinstance(result, (tuple, list)) else [result]
    sx = sp.Symbol("x")
    d = sp.Function("y")(sx)
    moving = False
    for eq in branches:
        assert eq.lhs == d
        body = eq.rhs
        derivative = body.diff(sx)
        assert body.subs(sx, anchor) == derivative.subs(sx, anchor) == 0
        for point in (anchor - 1, anchor + 1):
            value = body.subs(sx, point)
            assert (
                sp.simplify(
                    derivative.subs(sx, point) - rate * value ** sp.Rational(2, 3)
                )
                == 0
            )
        moving |= body.subs(sx, anchor + 1) == sp.Rational(rate, 3) ** 3
    assert moving
