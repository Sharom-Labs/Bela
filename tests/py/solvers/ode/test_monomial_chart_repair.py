"""Refuted explicit families are repaired by checked first integrals."""

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.solvers.ode.ode import dsolve_native


@pytest.mark.parametrize("solve", [s.dsolve, dsolve_native])
@pytest.mark.parametrize("chart", [1, -2])
def test_monomial_chart_verifies_original_equation(solve, chart):
    x = s.Symbol("x")
    y = s.Function("y")(x)
    v = y.diff(x)
    if chart == 1:
        ode = v + (2 * x**3 - y**3) * y / (x * (-(x**3) + 2 * y**3))
    else:
        ode = x**2 * y**2 + (x**3 * y - x) * v - 2 * y
    candidate = solve(ode, y)
    slope = s.solve(ode, v)[0]
    residual = (candidate.lhs - candidate.rhs).diff(x)
    assert residual.has(v)
    assert s.cancel(residual.subs(v, slope)) == 0


@pytest.mark.parametrize("solve", [s.dsolve, dsolve_native])
@pytest.mark.parametrize("swap", [False, True])
def test_homogeneous_inversion_does_not_invent_an_arbitrary_slope(solve, swap):
    # Abbasi rows 5308, 5310, 7043, and 11623. Check the first integral
    # against the original slope without using either ODE solver as oracle.
    import sympy as sp

    def equation(module):
        x = module.Symbol("x")
        y = module.Function("y")(x)
        a, b = x**3 - 2 * y**3, 2 * x**3 - y**3
        if swap:
            a, b = b, a
        return x, y, x * a * y.diff(x) - b * y, b * y / (x * a)

    x, y, _, slope = equation(sp)
    _, f, source, _ = equation(s)
    found = sp.sympify(s.srepr(solve(source, f)))
    curve = found.lhs - found.rhs
    v = y.diff(x)
    derivative = curve.diff(x)
    assert derivative.has(v)
    assert sp.cancel(derivative.xreplace({v: slope})) == 0


@pytest.mark.parametrize("solve", [s.dsolve, dsolve_native])
def test_trigonometric_ivp_preserves_the_sine_addition_chart(solve):
    import sympy as sp

    def problem(lib):
        x = lib.Symbol("x")
        y = lib.Function("y")(x)
        ode = y.diff(x) + lib.sin(x + y) / (lib.cos(x) * lib.sin(y)) - 1
        point = lib.pi / 4
        return x, y, ode, {y.subs(x, point): point}

    x, y, ode, ics = problem(sp)
    assert sp.__version__ == "1.14.0"
    expected = sp.dsolve(ode, y, ics=ics)
    _, f, source, data = problem(s)
    result = sp.sympify(s.srepr(solve(source, f, ics=data)))
    assert result == expected == sp.Eq(y, sp.acos(1 / (2 * sp.cos(x))))
    point = sp.pi / 4
    assert result.rhs.subs(x, point) == point
    assert (
        ode.xreplace({y: point, y.diff(x): result.rhs.diff(x).subs(x, point)}).subs(
            x, point
        )
        == 0
    )
