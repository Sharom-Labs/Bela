"""The translated homogeneous log equation retains its log offset."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


@pytest.mark.parametrize("solve", [sr.dsolve, dsolve_native])
def test_affine_log_lambert_solution(solve):
    def equation(lib):
        x = lib.Symbol("x")
        y = lib.Function("y")(x)
        u = (x + y) / (x + 3)
        return x, y, (y.diff(x) + 1) * lib.log(u) - u

    _, f, source = equation(sr)
    returned = sr.srepr(solve(source, f))
    x, y, ode = equation(sp)
    answer = sp.sympify(returned)
    assert answer.lhs == y
    (w,) = answer.rhs.atoms(sp.LambertW)
    c = sp.Symbol("C1")
    # At x=0 choose the integration constant so that the principal W is 1.
    # The implication follows from strict monotonicity of w*exp(w) for w >= 0.
    (parameter,) = sp.solve(w.args[0].subs(x, 0) - sp.E, c)
    at_point = {x: 0, c: parameter}
    assert sp.simplify(w.args[0].subs(at_point) - sp.E) == 0
    body = answer.rhs
    value = body.xreplace({w: sp.S.One}).subs(at_point)
    slope = body.diff(x).xreplace({w: sp.S.One}).subs(at_point)
    assert sp.simplify(ode.xreplace({y: value, y.diff(x): slope}).subs(x, 0)) == 0
    if solve is sr.dsolve:
        assert sp.__version__ == "1.14.0"
        assert returned == sp.srepr(sp.dsolve(ode, y))
