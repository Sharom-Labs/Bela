"""Default ordinary IVPs: independent residual and initial-data checks."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr

from just.benchmarks.cas_suite.ode_independent_replay import check_scalar


def witness(m, case):
    x = m.Symbol("t" if case in (2363, 2544) else "x")
    y = m.Function("y")(x)
    p = y.diff(x)
    q = p.diff(x)
    if case == 1742:
        return (x**2 - 1) * q + 4 * x * p + 2 * y, y, 0, -5, 1
    if case == 1788:
        return (3 * x - 1) * q - (3 * x + 2) * p - (6 * x - 8) * y, y, 0, 2, 3
    if case in (2363, 2544):
        return q + x * p + y, y, 0, 0, 1
    if case == 15181:
        return (x**2 + 1) * q + (x - 1) * p + y, y, 0, 0, 1
    if case == 18752:
        return (x - 2) * q + p + (x - 2) * m.tan(x) * y, y, 3, 1, 2
    if case == 22100:
        return q + m.exp(x) * p + (x + 1) * y, y, 1, 0, 0
    if case == 23308:
        return (1 - x) * q - x * p + m.exp(x) * y, y, 0, 0, 4
    if case == 23314:
        return q + m.sin(x) * p + m.exp(x) * y, y, 0, 0, 0
    raise AssertionError(case)


def conditions(y, point, value, slope):
    x = y.args[0]
    return {y.subs(x, point): value, y.diff(x).subs(x, point): slope}


def assert_closed_form(ode, y, point, value, slope, answer):
    x = y.args[0]
    assert not answer.rhs.has(sp.Order, sp.Integral)
    assert answer.rhs.free_symbols == {x}
    assert sp.simplify(ode.subs(y, answer.rhs).doit()) == 0
    assert sp.simplify(answer.rhs.subs(x, point) - value) == 0
    assert sp.simplify(answer.rhs.diff(x).subs(x, point) - slope) == 0


@pytest.mark.parametrize("case", [1742, 1788, 2363, 2544])
def test_default_ivp_in_closed_form(case):
    ode, y, point, value, slope = witness(sr, case)
    answer = sr.dsolve(ode, func=y, ics=conditions(y, point, value, slope))
    assert_closed_form(*witness(sp, case), sp.sympify(sr.srepr(answer)))


@pytest.mark.parametrize("case", [15181, 18752, 22100, 23308, 23314])
def test_default_ivp_corpus(case):
    ode, y, point, value, slope = witness(sr, case)
    answer = sr.dsolve(ode, func=y, ics=conditions(y, point, value, slope))
    candidate = sp.sympify(sr.srepr(answer))
    ref, f, *_ = witness(sp, case)
    tail = candidate.rhs.getO()
    assert tail is not None and tail.point == (point,) and tail.getn() == 6
    evidence = check_scalar(sp, ref, f, conditions(f, point, value, slope), candidate)
    assert evidence["verdict"] == "residual-zero", evidence


def reviewed(m, point, **opts):
    x = m.Symbol("x")
    y = m.Function("y")(x)
    ode = y.diff(x, 2) + x * y.diff(x) + y
    value, slope = (1, 2) if point else (2, 3)
    return m.dsolve(ode, y, ics=conditions(y, point, value, slope), **opts)


@pytest.mark.parametrize("point, options", [(1, {"x0": 1}), (0, {"n": 1})])
def test_options_of_a_series_leave_a_closed_form(point, options):
    """The options are for the series methods only."""
    x = sp.Symbol("x")
    y = sp.Function("y")(x)
    ode = y.diff(x, 2) + x * y.diff(x) + y
    value, slope = (1, 2) if point else (2, 3)
    answer = sp.sympify(sr.srepr(reviewed(sr, point, **options)))
    assert_closed_form(ode, y, point, value, slope, answer)


@pytest.mark.parametrize("point, options", [(1, {"x0": 1}), (0, {"n": 1})])
def test_options_of_a_series_with_initial_conditions(point, options):
    """An equation without a closed form."""
    x = sr.Symbol("x")
    y = sr.Function("y")(x)
    ode = y.diff(x, 2) - (x**2 + 2) * y
    answer = sr.dsolve(ode, y, ics=conditions(y, point, 2, 3), **options)
    jet = sp.sympify(sr.srepr(answer)).rhs
    x = sp.Symbol("x")
    assert jet.getO() == sp.Order((x - point) ** 6, (x, point))
    solution = jet.removeO()
    assert solution.subs(x, point) == 2
    assert solution.diff(x).subs(x, point) == 3
    rest = solution.diff(x, 2) - (x**2 + 2) * solution
    rest = rest.subs(x, x + point).expand()
    assert all(rest.coeff(x, k) == 0 for k in range(4))
