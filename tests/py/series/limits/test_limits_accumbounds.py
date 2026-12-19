"""Limits and series that compute with AccumulationBounds, against SymPy:
cases from SymPy's sympy/series/tests/test_limits.py and test_nseries.py
and more."""

import json

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

PRELUDE = """
from {M}.series.limits import heuristics
x, y, k = symbols('x y k')
n = Symbol('n', integer=True, positive=True)
"""

CASES = [
    "limit(sin(x), x, oo)",
    "limit(frac(x)**x, x, -oo)",
    "limit(floor(x + S.Half) - floor(x), x, oo)",
    "limit(ceiling(x + S.Half) - ceiling(x), x, oo)",
    "limit(sin(x)**log(x), x, oo)",
    "limit(sin(1/x), x, 0)",
    "limit(exp(sin(x)), x, oo)",
    "limit(x + sin(x), x, oo)",
    "limit(atan(1/x), x, 0, '+-')",
    "heuristics(x*sin(1/x), x, 0, '+')",
    "floor(1/x).series(x, n=3)",
    "(sin(1/x)).as_leading_term(x)",
    "(cos(1/x) + x).as_leading_term(x)",
    "atan(zoo)",
]


def run(M, expr):
    ns = public(M)
    exec(PRELUDE.format(M=M.__name__), ns)  # noqa: S102
    try:
        r = eval(expr, ns)
    except (ValueError, NotImplementedError) as e:
        return type(e).__name__
    return M.srepr(r) if r is not None else "None"


@pytest.mark.parametrize("expr", CASES)
def test_same_as_sympy(expr, sympy_reference):
    case = ["limits-accumbounds", expr]
    got = sympy_reference.measure("sympy_bela", case, lambda: run(sympy_bela, expr))
    expected = json.loads(
        sympy_reference.expected(case, lambda: json.dumps(run(sympy, expr)))
    )
    # #28361: only this reviewed expectation changes; retain its actual call.
    if expr == "atan(zoo)":
        expected = "atan(zoo)"
    assert got == expected
