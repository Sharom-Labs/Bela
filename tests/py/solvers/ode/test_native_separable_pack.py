"""Independent residual tests for the native separable rule pack."""

import pytest
import sympy as sp
import sympy_bela.sympy as s
from sympy_bela.sympy.solvers.ode.ode import dsolve_native

from just.benchmarks.cas_suite.ode_series_check import formal_jet
from just.benchmarks.cas_suite.ode_verify import implicit_residual, symbolic

solve = dsolve_native


def independent(value):
    return sp.sympify(s.srepr(value))


def test_separable_factors_with_denominator():
    x = s.Symbol("x")
    y = s.Function("y")(x)
    ode = y.diff(x) - (1 + s.sqrt(x)) / (1 + s.sqrt(y))
    curve = solve(ode, y)
    assert curve.lhs != y and curve.rhs != y
    assert implicit_residual(independent(ode), independent(curve), independent(y), sp)


def test_anchored_quadrature_checks_original_initial_value():
    x = s.Symbol("x")
    y = s.Function("y")(x)
    ode = y.diff(x) - 3 * x**2 / (3 * y**2 - 4)
    got = solve(ode, y, ics={y.subs(x, 1): s.S.Zero})
    ref_y = independent(y)
    ref_ode, ref_got = independent(ode), independent(got)
    assert symbolic(ref_ode, ref_got, ref_y, {ref_y.func(1): sp.S.Zero}, sp)["passed"]
    assert not symbolic(ref_ode, ref_got, ref_y, {ref_y.func(2): sp.S.Zero}, sp)[
        "passed"
    ]


def test_equilibrium_is_not_divided_away():
    x = s.Symbol("x")
    y = s.Function("y")(x)
    ode = y.diff(x) - y**3 * s.sin(x)
    assert solve(ode, y, ics={y.subs(x, 0): s.S.Zero}) == s.Eq(y, 0)


@pytest.mark.parametrize(
    "pole,coefficient", [(1, 1), (1, -sp.Rational(1, 2)), (2, 1), (3, -2)]
)
def test_requested_singular_first_order_jet(pole, coefficient):
    x = s.Symbol("x")
    y = s.Function("y")(x)
    ode = x**pole * y.diff(x) + s.sympify(str(coefficient)) * y
    got = solve(ode, y, hint="1st_power_series", n=6, x0=0)
    proof = formal_jet(independent(ode), independent(got), independent(y), {}, sp)
    assert proof["verdict"] == "checked_jet"
    assert independent(got).rhs.getO().getn() == 6
    assert (independent(got).rhs.removeO() == 0) == (pole > 1)


def test_cotangent_ivp_at_its_removable_tangent_pole():
    x = s.Symbol("x")
    y = s.Function("y")(x)
    equation = x * y.diff(x) + (x / s.tan(x) + 1) * y
    answer = solve(equation, y, ics={y.subs(x, s.pi / 2): s.Integer(2)})
    assert answer.lhs == y
    assert answer.rhs.subs(x, s.pi / 2) == 2
    xr = sp.Symbol("x")
    yr = independent(answer).rhs
    assert sp.trigsimp(xr * yr.diff(xr) + (xr / sp.tan(xr) + 1) * yr) == 0


def test_symbolic_power_zero_datum_reports_parameter_strata():
    t, a = s.symbols("t a")
    y = s.Function("y")(t)
    ode = y.diff(t) - t * y**a
    curve = solve(ode, y, ics={y.subs(t, 0): s.S.Zero})
    assert curve.lhs == y
    original, body, tr, ar, yr = map(independent, (ode, curve.rhs, t, a, y))
    for exponent, expected in [
        (0, tr**2 / 2),
        (1, sp.S.Zero),
        (sp.Rational(1, 2), sp.S.Zero),
    ]:
        selected = body.subs(ar, exponent)
        assert selected == expected and selected.subs(tr, 0) == 0
        assert original.subs(ar, exponent).subs(yr, selected).doit().simplify() == 0
    assert body.subs(ar, -1) == sp.nan
    assert body.subs(ar, 1 + sp.I) == sp.nan
