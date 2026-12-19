"""The squared curvature equation cannot select both circular-arc signs."""

import pytest
import sympy as sp
import sympy_bela.sympy as s
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


@pytest.mark.parametrize("solve", [s.dsolve, dsolve_native])
def test_circular_arc_keeps_principal_curvature_sign(solve):
    x, r = s.symbols("x r")
    y = s.Function("y")(x)
    ode = r * y.diff(x, 2) - (1 + y.diff(x) ** 2) ** s.Rational(3, 2)
    candidate = solve(ode, y)
    u = sp.sympify(s.srepr(candidate)).rhs
    x, r, c1, c2 = sp.symbols("x r C1 C2")
    for point, radius in [(0, 2), (1, 2), (3, 2), (1, -2)]:
        data = {x: point, r: radius, c1: 0, c2: 0}
        slope = sp.simplify(u.diff(x).subs(data))
        curvature = sp.simplify(u.diff(x, 2).subs(data))
        assert (
            sp.simplify(radius * curvature - (1 + slope**2) ** sp.Rational(3, 2)) == 0
        )


@pytest.mark.parametrize("solve", [s.dsolve, dsolve_native])
def test_linear_curvature_preserves_the_principal_slope(solve):
    x, a = s.symbols("x a")
    y = s.Function("y")(x)
    ode = y.diff(x, 2) - 2 * a * x * (1 + y.diff(x) ** 2) ** s.Rational(3, 2)
    body = sp.sympify(s.srepr(solve(ode, y))).rhs
    x, a, c2 = sp.symbols("x a C2")
    for coefficient in [sp.Rational(1, 4), -sp.Rational(1, 4), sp.Integer(2)]:
        at = {x: 1, a: coefficient, c2: 0}
        slope = sp.simplify(body.diff(x).subs(at))
        curvature = sp.simplify(body.diff(x, 2).subs(at))
        assert (
            sp.simplify(
                curvature - 2 * coefficient * (1 + slope**2) ** sp.Rational(3, 2)
            )
            == 0
        )
