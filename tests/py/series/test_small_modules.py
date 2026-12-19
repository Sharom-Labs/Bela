"""finite_diff, finite_diff_kauers (sympy.series.kauers), richardson,
shanks (sympy.series.acceleration) and approximants against SymPy."""

import json

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

PRELUDE = """
from {M}.series.kauers import finite_diff, finite_diff_kauers
from {M}.series.acceleration import richardson, shanks
x, y, z, m, n, w, k, t = symbols('x y z m n w k t')
"""

CASES = [
    "finite_diff(exp(x)*x, x, 2)",
    "finite_diff_kauers(Sum(x*y, (x, 1, y), (y, 1, n)))",
    "richardson((1 + 1/n)**n, n, 10, 5)",
    "richardson(1/n + 1/n**2, n, 3, 2)",
    "shanks(Sum(Integer(-1)**(k + 1) / k, (k, 1, n)), n, 5)",
    "shanks(Sum(Integer(-1)**(k + 1) / k, (k, 1, n)), n, 4, 2)",
    "shanks(Sum(1/k**2, (k, 1, n)), n, 3, 1)",
    "list(approximants([0, 1, 0, 1, 2, 0, 3], t))",
    "list(approximants([0, 0, 0]))",
    "list(approximants([Rational(1, 2), 3, x, 1]))",
    "list(approximants([sum(binomial(j, i)*x**i for i in range(j + 1)) for j in range(6)], t, simplify=True))",
]


def run(M, expr):
    ns = public(M)
    exec(PRELUDE.format(M=M.__name__), ns)  # noqa: S102
    r = eval(expr, ns)
    if isinstance(r, list):
        return [M.srepr(e) for e in r]
    return M.srepr(r)


@pytest.mark.parametrize("expr", CASES)
def test_same_as_sympy(expr, sympy_reference):
    case = ["series-small", expr]
    got = sympy_reference.measure("sympy_bela", case, lambda: run(sympy_bela, expr))
    expected = json.loads(
        sympy_reference.expected(case, lambda: json.dumps(run(sympy, expr)))
    )
    assert got == expected
