"""A variable integrating factor must not rescale the forcing term."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


def problem(s):
    x = s.Symbol("x")
    y = s.Function("y")(x)
    return x, y, 2 * x - 4 * (x + 1) * y.diff(x) + 3 * y - 1


@pytest.mark.parametrize("solve", [sr.dsolve, dsolve_native])
def test_affine_linear_particular_matches_original_forcing(solve):
    x, y, ode = problem(sp)
    _, f, source = problem(sr)
    answer = sp.sympify(sr.srepr(solve(source, f)))
    assert answer.lhs == y
    residual = ode.xreplace({y: answer.rhs, y.diff(x): answer.rhs.diff(x)})
    assert sp.simplify(residual.subs(x, 0)) == 0
    assert sp.__version__ == "1.14.0"
    assert sp.srepr(answer) == sp.srepr(sp.dsolve(ode, y))
