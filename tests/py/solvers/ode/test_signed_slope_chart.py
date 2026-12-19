"""Do not choose the sign of the slope independently of the ODE."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


@pytest.mark.parametrize("solve", [sr.dsolve, dsolve_native])
@pytest.mark.parametrize("divide", [False, True], ids=["5691", "6893"])
def test_signed_slope_keeps_both_regular_real_charts(solve, divide):
    x = sr.Symbol("x")
    y = sr.Function("y")(x)
    slope = y.diff(x)
    root = sr.sqrt(1 + slope**2)
    source = slope - root / x if divide else root - x * slope
    answer = solve(source, y)
    curve = sp.sympify(sr.srepr(answer))
    assert isinstance(curve, sp.Equality)
    xx = sp.Symbol("x")
    body = curve.rhs
    for sign in (-1, 1):
        point = sign * sp.Rational(5, 4)
        assert sp.simplify(body.diff(xx).subs(xx, point)) == sign * sp.Rational(4, 3)
    assert body.subs(xx, 1) is sp.nan
    assert body.subs(xx, -1) is sp.nan


@pytest.mark.parametrize("solve", [sr.dsolve, dsolve_native])
@pytest.mark.parametrize("reverse", [False, True], ids=["5689", "6892"])
def test_affine_slope_radical_never_uses_the_wrong_orientation(solve, reverse):
    x, a = sr.symbols("x a")
    y = sr.Function("y")(x)
    dy = y.diff(x)
    source = a * dy - x + sr.sqrt(1 + dy**2)
    raw = solve(-source if reverse else source, y)
    branches = raw if isinstance(raw, list) else [raw]
    x, a = sp.symbols("x a")
    curves = [sp.sympify(sr.srepr(branch)).rhs for branch in branches]
    for av, point, expected in [
        (2, 1, [0]),
        (2, -1, [-sp.Rational(4, 3)]),
        (0, 2, [-sp.sqrt(3), sp.sqrt(3)]),
        (1, 2, [sp.Rational(3, 4)]),
    ]:
        slopes = set()
        for body in curves:
            specialised = body.subs(a, av)
            if specialised.subs(x, point) is not sp.nan:
                slopes.add(sp.simplify(specialised.diff(x).subs(x, point)))
        assert slopes == set(expected)
