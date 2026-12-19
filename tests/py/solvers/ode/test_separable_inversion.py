"""Keep the checked invariant when inverting a rational separable equation."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr


@pytest.mark.parametrize("expanded", [False, True], ids=["5283", "14023"])
def test_rational_separation_retains_invariant_and_equilibria(expanded):
    def problem(s):
        x = s.Symbol("x")
        y = s.Function("y")(x)
        forcing = x * (2 - 2 * y**2) * y if expanded else 2 * x * (1 - y**2) * y
        return x, y, forcing + (1 + x**2) * (1 + y**2) * y.diff(x)

    x, y, ode = problem(sp)
    _, f, source = problem(sr)
    answers = sr.dsolve(source, f)
    curves = [sp.sympify(sr.srepr(eq)) for eq in answers]
    assert {eq.rhs for eq in curves if eq.lhs == y} == {-1, 1}
    (curve,) = [eq for eq in curves if eq.lhs != y]
    assert sp.cancel((curve.lhs - curve.rhs).diff(x) * (1 - y**2) ** 2 - ode) == 0
