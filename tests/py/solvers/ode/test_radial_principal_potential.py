"""Check two radial first integrals without choosing a sign after squaring."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


def problem(lib, row):
    x, m = lib.symbols("x m")
    y = lib.Function("y")(x)
    p = y.diff(x)
    w = lib.sqrt(x**2 + y**2)
    if row == 15389:
        return x, y, (x + y * p) / w - m, lib.S.One
    return x, y, x / p - w + y, p / w


@pytest.mark.parametrize(
    ("row", "solve"),
    [
        (15389, dsolve_native),
        (15390, dsolve_native),
        (15390, sr.dsolve),
    ],
)
def test_radial_principal_potential(row, solve):
    _, y, ode, _ = problem(sr, row)
    answer = sp.sympify(sr.srepr(solve(ode, y)))
    x, y, ode, multiplier = problem(sp, row)
    assert isinstance(answer, sp.Equality) and answer.lhs != y
    assert sp.cancel((answer.lhs - answer.rhs).diff(x) - multiplier * ode) == 0
