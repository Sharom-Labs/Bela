"""The separated primitive must keep the principal cube root."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


def problem(lib):
    x = lib.Symbol("x")
    y = lib.Function("y")(x)
    return x, y, y.diff(x) + (3 - x) * (y + 1) ** lib.Rational(2, 3)


@pytest.mark.parametrize("solve", [sr.dsolve, dsolve_native])
def test_translated_cubic_potential(solve):
    _, y, ode = problem(sr)
    result = sp.sympify(sr.srepr(solve(ode, y)))
    x, y, ode = problem(sp)
    branches = result if isinstance(result, (list, tuple)) else [result]
    (curve,) = [eq for eq in branches if eq.lhs != y]
    (equilibrium,) = [eq for eq in branches if eq.lhs == y]
    assert equilibrium == sp.Eq(y, -1)
    assert ode.xreplace({y: equilibrium.rhs, y.diff(x): sp.S.Zero}) == 0
    assert curve.lhs == 3 * (y + 1) ** sp.Rational(1, 3)
    assert (
        sp.simplify(
            (curve.lhs - curve.rhs).diff(x) * (y + 1) ** sp.Rational(2, 3) - ode
        )
        == 0
    )
