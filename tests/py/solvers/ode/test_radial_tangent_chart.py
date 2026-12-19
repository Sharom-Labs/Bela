"""A derivative reduction must not return a curve on its excluded divisor."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


@pytest.mark.parametrize("expanded", [False, True])
@pytest.mark.parametrize("native", [True, False])
def test_radial_tangent_chart(expanded, native):
    x, a = sr.symbols("x a")
    f = sr.Function("y")(x)
    p = f.diff(x)
    r = sr.sqrt(x**2 + f**2)
    if expanded:
        source = sr.Eq(a**2 * r + 2 * x * f * p + (a**2 * r - x**2) * p**2 - f**2, 0)
    else:
        source = a**2 * r * (1 + p**2) - (x * p - f) ** 2
    solve = dsolve_native if native else sr.dsolve
    branches = [sp.sympify(sr.srepr(eq)) for eq in solve(source, f)]
    x, a, u = sp.symbols("x a u")
    f = sp.Function("y")(x)
    # Both off-circle charts give slopes at (2,0). On the circle, a
    # different regular point gives a horizontal tangent. At x=0, use
    # the chart with y as the nonzero angular denominator.
    for point, expected in [((2, 0), {-1, 1}), ((0, 1), {0}), ((0, 2), {-1, 1})]:
        slopes = set()
        at = {x: point[0], u: point[1]}
        radius = sp.sqrt(point[0] ** 2 + point[1] ** 2)
        for eq in branches:
            curve = (eq.lhs - eq.rhs).xreplace({f: u}).subs(a, 1)
            level = sp.simplify(curve.subs(at, simultaneous=True))
            if level.has(sp.nan, sp.zoo) or (not level.free_symbols and level != 0):
                continue
            partial_y = curve.diff(u).subs(at, simultaneous=True)
            if partial_y == 0:
                continue
            slope = sp.simplify(-curve.diff(x).subs(at, simultaneous=True) / partial_y)
            assert (
                sp.simplify(
                    radius * (1 + slope**2) - (point[0] * slope - point[1]) ** 2
                )
                == 0
            )
            slopes.add(slope)
        assert slopes == expected
