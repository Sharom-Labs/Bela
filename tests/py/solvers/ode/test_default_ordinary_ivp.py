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


@pytest.mark.parametrize(
    "case", [1742, 1788, 2363, 2544, 15181, 18752, 22100, 23308, 23314]
)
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


def test_reviewed_explicit_shift_preserves_pinned_error():
    with pytest.raises(ValueError, match="Couldn't solve for initial conditions"):
        reviewed(sp, 1, x0=1)
    with pytest.raises(ValueError, match="Couldn't solve for initial conditions"):
        reviewed(sr, 1, x0=1)


def test_reviewed_default_n_one_preserves_pinned_output():
    assert sr.srepr(reviewed(sr, 0, n=1)) == sp.srepr(reviewed(sp, 0, n=1))
