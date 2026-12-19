"""Retain the range of the original principal square root of the slope."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


@pytest.mark.parametrize("solve", [sr.dsolve, dsolve_native])
def test_dalembert_principal_slope(solve):
    x = sr.Symbol("x")
    y = sr.Function("y")(x)
    p = y.diff(x)
    result = solve(x * p + y - 4 * sr.sqrt(p), y)
    x, u = sp.symbols("x u")
    f = sp.Function("y")(x)
    answers = [sp.sympify(sr.srepr(candidate)) for candidate in result]
    assert [answer for answer in answers if answer.lhs == f] == [sp.Eq(f, 0)]
    for value, expected in [(-5, {25}), (3, {1, 9})]:
        slopes = set()
        for eq in answers:
            if eq.lhs == f:
                continue
            left = eq.lhs.xreplace({f: u})
            at = {x: 1, u: value}
            if left.subs(at, simultaneous=True) is sp.nan:
                continue
            slope = sp.simplify(
                (-left.diff(x) / left.diff(u)).subs(at, simultaneous=True)
            )
            assert sp.simplify(slope + value - 4 * sp.sqrt(slope)) == 0
            slopes.add(slope)
        assert slopes == expected
