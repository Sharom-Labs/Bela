"""Keep the unsquared radius on the pinned wrong-root drift chart."""

import sympy as sp
import sympy_bela.sympy as sr


def test_radius_drift_compatibility_preserves_principal_root():
    x, m = sr.symbols("x m")
    y = sr.Function("y")(x)
    w = sr.sqrt(x**2 + y**2)
    ode = (x + y * y.diff(x)) / w - m
    answer = sp.sympify(sr.srepr(sr.dsolve(ode, y)))
    x, m, y, w, ode = (sp.sympify(sr.srepr(e)) for e in (x, m, y, w, ode))
    assert isinstance(answer, sp.Equality) and answer.lhs == w
    assert sp.cancel((answer.lhs - answer.rhs).diff(x) - ode) == 0
