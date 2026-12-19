"""A monomial reduction must preserve its differentiated invariant."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


@pytest.mark.parametrize("native", [True, False])
def test_monomial_rational_invariant(native):
    x = sr.Symbol("x")
    y = sr.Function("y")(x)
    ode = x * y**2 - (2 * x * x * y + x) * y.diff(x) + y
    solve = dsolve_native if native else sr.dsolve
    result = sp.sympify(sr.srepr(solve(ode, y)))
    source, x, y = (sp.sympify(sr.srepr(e)) for e in (ode, x, y))
    branches = result if isinstance(result, (list, tuple)) else [result]
    (curve,) = [eq for eq in branches if eq.lhs != y]
    assert sp.cancel((curve.lhs - curve.rhs).diff(x) + 6 * y**2 * source / x**4) == 0
    equilibria = [eq.rhs for eq in branches if eq.lhs == y]
    assert set(equilibria) == {sp.S.Zero, -2 / (3 * x)}
    for branch in equilibria:
        assert sp.cancel(source.xreplace({y: branch, y.diff(x): branch.diff(x)})) == 0
