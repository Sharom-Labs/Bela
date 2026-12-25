"""fourier_series, FourierSeries and FiniteFourierSeries against SymPy, on
cases from SymPy's sympy/series/tests/test_fourier.py and more. Results
holding dummies compare by str."""

import json

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public
from relational_display import assert_relational_display, without_real_bounds

PRELUDE = """
from {M}.series.fourier import fourier_series, FourierSeries, FiniteFourierSeries
x, y, z = symbols('x y z')
fo = fourier_series(x, (x, -pi, pi))
fe = fourier_series(x**2, (-pi, pi))
fp = fourier_series(Piecewise((0, x < 0), (pi, True)), (x, -pi, pi))
ff = fourier_series(sin(x)**2)
"""

CASES = [
    "fo",
    "fe",
    "ff",
    "fe.term(0)",
    "fe.truncate(5)",
    "fo[:4]",
    "fe[2]",
    "fo.interval",
    "fo.length",
    "fo.L",
    "fo.free_symbols",
    "fo.subs(y, 2) == fo",
    "fourier_series(exp(x), (x, -1, 1)).truncate(2)",
    "fourier_series(sin(x)**6).interval",
    "fourier_series(sin(x)**6)[:4]",
    "ff.scale(2)",
    "ff.shiftx(1)",
    "ff + ff",
    "ff + 1",
]


def show(M, r):
    if isinstance(r, (list, tuple)):
        return [show(M, t) for t in r]
    if isinstance(r, (set, frozenset)):
        return sorted(show(M, t) for t in r)
    return str(r)


def run(M, expr):
    ns = public(M)
    exec(PRELUDE.format(M=M.__name__), ns)  # noqa: S102
    try:
        return show(M, eval(expr, ns))
    except (ValueError, TypeError, IndexError, NotImplementedError) as e:
        return type(e).__name__


@pytest.mark.parametrize("expr", CASES)
def test_same_as_sympy(expr, sympy_reference):
    case = ["fourier", expr]
    got = sympy_reference.measure("sympy_bela", case, lambda: run(sympy_bela, expr))
    text = sympy_reference.expected(case, lambda: json.dumps(run(sympy, expr)))
    expected = json.loads(without_real_bounds(text))
    assert_relational_display(got, expected)
