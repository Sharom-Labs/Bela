"""Preserve the principal root when the chart variable is a derivative."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


def problem(s):
    x = s.Symbol("x")
    y = s.Function("y")(x)
    a, b = y.diff(x, 2), y.diff(x, 3)
    return x, y, (1 - b) * s.sqrt(1 + a**2) - a * b


@pytest.mark.parametrize("solve", [sr.dsolve, dsolve_native])
def test_signed_derivative_radical_keeps_original_chart(solve):
    x, y, ode = problem(sp)
    _, f, source = problem(sr)
    answer = sp.sympify(sr.srepr(solve(source, f)))
    assert answer.lhs == y
    body = answer.rhs.subs({"C1": 0, "C2": 0, "C3": 2})
    assert body.subs(x, 0) is sp.nan
    for at in (3, 4, 5):
        values = {
            d: body.diff(x, d.derivative_count).subs(x, at)
            for d in ode.atoms(sp.Derivative)
        }
        assert sp.simplify(ode.xreplace(values)) == 0
