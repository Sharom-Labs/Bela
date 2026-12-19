"""Keep the original radical and divisor in the separated chart (22421)."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


def problem(lib):
    x = lib.Symbol("x")
    y = lib.Function("y")(x)
    w = lib.sqrt(x - y)
    return x, y, w, y.diff(x) - (1 + w) / (1 - w)


@pytest.mark.parametrize("solve", [sr.dsolve, dsolve_native])
def test_translated_radical_divisor(solve):
    _, y, _, ode = problem(sr)
    result = sp.sympify(sr.srepr(solve(ode, y)))
    x, y, w, ode = problem(sp)
    branches = result if isinstance(result, (list, tuple)) else [result]
    (curve,) = [eq for eq in branches if eq.lhs != y]
    assert [eq for eq in branches if eq.lhs == y] == [sp.Eq(y, x)]
    assert ode.xreplace({y: x, y.diff(x): sp.S.One}) == 0
    assert sp.cancel((curve.lhs - curve.rhs).diff(x) * 2 * w / (1 - w) - ode) == 0
