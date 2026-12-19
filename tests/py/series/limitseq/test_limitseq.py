"""difference_delta and limit_seq against SymPy, on cases from SymPy's
sympy/series/tests/test_limitseq.py and more."""

import json

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

PRELUDE = """
from {M}.series.limitseq import difference_delta as dd, limit_seq
n, m, k = symbols('n m k', integer=True)
x, y, z = symbols('x y z')
"""

CASES = [
    "dd(x)",
    "dd(5)",
    "dd(exp(n), n)",
    "dd(sin(n)*n, n)",
    "limit_seq(n*m)",
    "limit_seq(n**2/(n + 1), n)",
    "limit_seq(log(n)/n, n)",
    "limit_seq(n**(1/n), n)",
    "limit_seq(5)",
]


def run(M, expr):
    ns = public(M)
    exec(PRELUDE.format(M=M.__name__), ns)  # noqa: S102
    try:
        r = eval(expr, ns)
    except (ValueError, TypeError, NotImplementedError, AttributeError) as e:
        return type(e).__name__
    return M.srepr(r) if r is not None else "None"


@pytest.mark.parametrize("expr", CASES)
def test_same_as_sympy(expr, sympy_reference):
    case = ["limitseq", expr]
    got = sympy_reference.measure("sympy_bela", case, lambda: run(sympy_bela, expr))
    expected = json.loads(
        sympy_reference.expected(case, lambda: json.dumps(run(sympy, expr)))
    )
    assert got == expected
