"""Check the symbolic Bernoulli chart, including both resonances."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


def problem(lib):
    x, k, n = lib.symbols("x k n")
    y = lib.Function("y")(x)
    return x, k, n, y, x * y.diff(x) - x**k * y**n - y


@pytest.mark.parametrize("solve", [sr.dsolve, dsolve_native])
def test_symbolic_bernoulli_chart(solve):
    _, _, _, y, ode = problem(sr)
    answer = sp.sympify(sr.srepr(solve(ode, y)))
    x, k, n, y, ode = problem(sp)
    branches = answer if isinstance(answer, (list, tuple)) else [answer]
    (chart,) = [eq for eq in branches if eq.lhs != y]
    (equilibrium,) = [eq for eq in branches if eq.lhs == y]
    assert equilibrium.subs(n, 2) == sp.Eq(y, 0)
    assert ode.subs(n, 2).xreplace({y: sp.S.Zero, y.diff(x): sp.S.Zero}) == 0
    for exponent, parameter in [
        (sp.Rational(5, 3), 0),
        (sp.Rational(5, 3), -sp.Rational(2, 3)),
        (1, 2),
        (1, 0),
        (0, 0),
        (2, 3),
    ]:
        eq = chart.subs({n: exponent, k: parameter}, simultaneous=True)
        expected_coordinate = y if exponent == 1 else y ** (1 - exponent)
        assert eq.lhs == expected_coordinate
        z = eq.rhs
        if exponent == 1:
            residual = x * z.diff(x) - (1 + x**parameter) * z
        else:
            r = 1 - exponent
            residual = x * z.diff(x) - r * (z + x**parameter)
        assert sp.simplify(residual) == 0
