"""Differentiate separated principal primitives without inverting them."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr


def equation(lib, row):
    x = lib.Symbol("x")
    y = lib.Function("y")(x)
    if row == 7403:
        scale = (1 + y**2) ** lib.Rational(-3, 2)
        ode = y.diff(x) - 3 * x**2 / scale
    elif row == 8684:
        scale = lib.S.One
        ode = y.diff(x) / lib.sqrt(y) + 1 / lib.sqrt(x)
    else:
        scale = lib.S.One
        ode = y.diff(x) / lib.sqrt(1 - y**2) + 1 / lib.sqrt(1 - x**2)
    return x, y, ode, scale


@pytest.mark.parametrize("row", [7403, 8684, 8685])
def test_separated_principal_potential(row):
    _, y, ode, _ = equation(sr, row)
    answer = sp.sympify(sr.srepr(sr.dsolve(ode, y)))
    _, y, ode, scale = equation(sp, row)
    branches = answer if isinstance(answer, list) else [answer]
    (curve,) = [eq for eq in branches if eq.lhs != y]
    assert sp.simplify((curve.lhs - curve.rhs).diff(y.args[0]) - scale * ode) == 0
    constants = [eq.rhs for eq in branches if eq.lhs == y]
    assert set(constants) == ({sp.I, -sp.I} if row == 7403 else set())
    for value in constants:
        assert ode.xreplace({y.diff(y.args[0]): sp.S.Zero, y: value}) == 0
