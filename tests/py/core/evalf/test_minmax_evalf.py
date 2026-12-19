"""`Max`/`Min` evaluate their numeric arguments under `evalf` (their
`AssocOp._eval_evalf`), as in SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "(1 + Max(1, x)).evalf(50)",
    "N(x*Max(1, x), 5)",
    "(x*Max(0, sqrt(x))).evalf(2)",
    "(0 - Max(1, x)).evalf(2)",
    "(Max(x, 1)/x).evalf(15)",
    "N(Min(1, x)**x, 5)",
    "Max(1, x).evalf()",
    "Max(pi, x).evalf(3)",
    "Min(Rational(1, 3), x, sqrt(2)).evalf()",
    "Max(1, x).evalf(subs={x: 3})",
]


def _run(m, case):
    ns = public(m)
    ns["x"] = m.Symbol("x")
    return m.srepr(eval(case, ns))


@pytest.mark.parametrize("case", CASES)
def test_minmax_evalf_as_sympy(case):
    assert _run(sympy_bela, case) == _run(sympy, case)
