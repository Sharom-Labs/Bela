"""Keep the unsquared radius on the pinned wrong-root drift chart."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr


@pytest.mark.parametrize("drift", [None, 1, -2])
def test_radius_drift_compatibility_preserves_principal_root(drift):
    x, m = sr.symbols("x m")
    m = m if drift is None else sr.sympify(drift)
    y = sr.Function("y")(x)
    w = sr.sqrt(x**2 + y**2)
    ode = (x + y * y.diff(x)) / w - m
    answer = sp.sympify(sr.srepr(sr.dsolve(ode, y)))
    x, m, y, w, ode = (sp.sympify(sr.srepr(e)) for e in (x, m, y, w, ode))
    assert isinstance(answer, sp.Equality) and answer.lhs == w
    assert sp.cancel((answer.lhs - answer.rhs).diff(x) - ode) == 0
