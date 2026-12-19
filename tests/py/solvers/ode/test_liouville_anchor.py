"""The coefficient of the x-quadrature must be fixed at the IVP anchor."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr
from sympy_bela.sympy.solvers.ode.ode import dsolve_native

from just.benchmarks.cas_suite.ode_chart_oracle import chart, probe


def problem(m, k, damping, value, point=1, slope=1):
    x = m.Symbol("x")
    f = m.Function("y")(x)
    d = f.diff(x)
    return (
        d.diff(x) + k * d**2 / f + damping * d / x,
        f,
        {f.subs(x, point): value, d.subs(x, point): slope},
    )


@pytest.mark.parametrize("k,damping,value", [(2, 0, 1), (-1, 1, 2)])
@pytest.mark.parametrize("native", [False, True])
@pytest.mark.parametrize("simplify", [True, False])
def test_held_liouville_binds_both_anchor_conditions(
    k, damping, value, native, simplify
):
    ode, f, ics = problem(sr, k, damping, value)
    solve = dsolve_native if native else sr.dsolve
    kwargs = {"hint": "Liouville_Integral", "ics": ics, "simplify": simplify}
    result = solve(ode, f, **kwargs)
    assert_held_chart(result, k, damping, value)


def assert_held_chart(result, k, damping, value):
    ode, f, _ = problem(sp, k, damping, value)
    result = sp.sympify(sr.srepr(result)).doit()
    x, u, relation, slope, residual = chart(ode, f, result)
    data = {x: 1, u: value}
    assert relation.subs(data) == 0 and slope.subs(data) == 1
    assert relation.diff(u).subs(data).is_zero is False
    evidence = probe(residual, [data, {x: 2, u: value + 1}, {x: 3, u: value + 2}])
    assert sp.cancel(residual) == 0
    assert evidence == ["contains-zero"] * 6


@pytest.mark.parametrize("native", [False, True])
def test_liouville_cubic_inverse_uses_the_anchored_principal_branch(native):
    ode, f, ics = problem(sr, 2, 0, 1)
    solve = dsolve_native if native else sr.dsolve
    result = solve(ode, f, hint="Liouville", ics=ics)
    ode, f, ics = problem(sp, 2, 0, 1)
    pinned = sp.dsolve(ode, f, hint="Liouville", ics=ics)
    assert sr.srepr(result) == sp.srepr(pinned)
    x, _, _, slope, residual = chart(ode, f, pinned)
    assert sp.cancel(residual) == 0
    assert pinned.rhs.subs(x, 1) == 1 and slope.subs(x, 1) == 1
    assert "excludes-zero" not in probe(residual, [{x: i} for i in (1, 2, 3)])


@pytest.mark.parametrize("k,damping,value", [(2, 0, 1), (-1, 1, 2)])
def test_default_held_liouville_preserves_the_anchor(k, damping, value):
    ode, f, ics = problem(sr, k, damping, value)
    result = sr.dsolve(ode, f, hint="Liouville_Integral", ics=ics)
    assert_held_chart(result, k, damping, value)


@pytest.mark.parametrize("point,value", [(0, 2), (1, 0)])
def test_correct_held_liouville_declines_singular_data(point, value):
    ode, f, ics = problem(sr, -1, 1, value, point=point)
    with pytest.raises(NotImplementedError, match="positive regular chart"):
        sr.dsolve(ode, f, hint="Liouville_Integral", ics=ics)


def test_held_liouville_zero_slope_stays_on_regular_equilibrium():
    ode, f, ics = problem(sr, -1, 1, 2, slope=0)
    result = sr.dsolve(ode, f, hint="Liouville_Integral", ics=ics)
    assert result == sr.Eq(f, 2)
