"""Squaring a derivative equation must not lose its principal sign."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


@pytest.mark.parametrize("order,native", [(2, True), (2, False), (3, True), (3, False)])
def test_principal_derivative_sine(order, native):
    x = sr.Symbol("x")
    y = sr.Function("y")(x)
    source = y.diff(x, order) - sr.sqrt(1 - y.diff(x, order - 1) ** 2)
    solve = dsolve_native if native else sr.dsolve
    result = sp.sympify(sr.srepr(solve(source, y)))
    x = sp.Symbol("x")
    phase = sp.Symbol(f"C{order}")
    branches = result if isinstance(result, list) else [result]
    (moving,) = [eq.rhs.subs(phase, 0) for eq in branches if eq.rhs.has(phase)]
    assert moving.subs(x, sp.pi) is sp.nan
    for point in (0, sp.pi / 4):
        z = moving.diff(x, order - 1).subs(x, point)
        assert (
            sp.simplify(moving.diff(x, order).subs(x, point) - sp.sqrt(1 - z**2)) == 0
        )
    assert {eq.rhs.diff(x, order - 1) for eq in branches if not eq.rhs.has(phase)} == {
        -1,
        1,
    }
