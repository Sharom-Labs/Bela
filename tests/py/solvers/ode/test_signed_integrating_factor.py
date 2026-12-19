"""A signed integrating factor must not become a principal square root."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


def problem(s, row):
    x = s.Symbol("x")
    y = s.Function("y")(x)
    d = y.diff(x)
    t = s.tan(x)
    ode = {
        4201: d / t + y - x,
        4202: d / t + y - t,
        4204: t * d - y + s.cos(x),
        4952: 2 * x**2 * (d + y / t) + x / t - 1,
        7941: x * d - (1 - x * t) * y - x**2 * s.cos(x),
    }[row]
    return x, y, ode


@pytest.mark.parametrize("solve", [sr.dsolve, dsolve_native])
@pytest.mark.parametrize("row", [4201, 4202, 4204, 4952, 7941])
def test_signed_trigonometric_factor_solves_original_equation(solve, row):
    _, f, source = problem(sr, row)
    answer = sp.sympify(sr.srepr(solve(source, f)))
    x, y, ode = problem(sp, row)
    assert answer.lhs == y
    if row == 4202 and solve is sr.dsolve:
        assert sp.__version__ == "1.14.0"
        assert sp.srepr(answer) == sp.srepr(sp.dsolve(ode, y))
    body = answer.rhs.subs({"C1": 0})
    for point in (sp.pi / 3, 2 * sp.pi / 3):
        values = {y: body.subs(x, point), y.diff(x): body.diff(x).subs(x, point)}
        assert sp.simplify(ode.xreplace(values).subs(x, point)) == 0


def test_pinned_signed_sine_keeps_its_printed_normal_form():
    assert sp.__version__ == "1.14.0"
    _, f, ode = problem(sr, 4204)
    _, y, source = problem(sp, 4204)
    assert sr.srepr(sr.dsolve(ode, f)) == sp.srepr(sp.dsolve(sp.Eq(source, 0), y))
