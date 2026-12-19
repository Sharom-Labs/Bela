"""An explicitly requested ordinary jet must meet the data at its centre."""

import pytest
import sympy as sp
import sympy_bela.sympy as sr

from just.benchmarks.cas_suite.ode_independent_replay import check_scalar


@pytest.mark.parametrize("row", [1932, 1934, 2428, 8980, 9524, 9537])
def test_explicit_ordinary_jet_checks_both_anchor_conditions(row):
    def problem(lib):
        x = lib.Symbol("x")
        y = lib.Function("y")(x)
        a, b, c, value, slope, n = {
            1932: (x + 1, x**2, 2 * x + 1, -2, 3, 6),
            1934: (x**2 + 1, x**2 + 2, x, -3, 5, 6),
            2428: (1, x, lib.exp(x), 1, 0, 6),
            8980: (1, 0, lib.exp(x), 1, 0, 6),
            9537: (1, 0, lib.cos(x), 1, 1, 8),
            9524: (x - 1, -x, 1, -2, 6, 8),
        }[row]
        ode = a * y.diff(x, 2) + b * y.diff(x) + c * y
        data = {y.subs(x, 0): value, y.diff(x).subs(x, 0): slope}
        return x, y, ode, data, n

    x, y, ode, data, n = problem(sp)
    opts = {"hint": "2nd_power_series_ordinary", "x0": 0, "n": n}
    _, f, source, constraints, _ = problem(sr)
    answer = sp.sympify(sr.srepr(sr.dsolve(source, f, ics=constraints, **opts)))
    assert answer.rhs.getO() == sp.O(x**n)
    assert check_scalar(sp, ode, y, data, answer)["verdict"] == "residual-zero"
