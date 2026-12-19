"""`log(x, b, evaluate=False)` keeps both arguments, and its evaluation
with a base, against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "log(x, 10, evaluate=False)",
    "log(x, 10, evaluate=False).args",
    "expand_log(log(x, 10, evaluate=False))",
    "simplify(log(x, 10, evaluate=False))",
    "log(x, 10, evaluate=False).func(*log(x, 10, evaluate=False).args)",
    "log(Rational(1, 8), 2)",
    "log(12, 2)",
    "log(Rational(9, 4), Rational(3, 2))",
    "log(x, E)",
    "log(2, 1)",
    "log(exp(p), exp(10), evaluate=False)",
    (
        "expand_log(log(log(exp(p), exp(10), evaluate=False),"
        " log(exp(p), exp(5), evaluate=False)))"
    ),
    (
        "simplify(log(log(exp(p), exp(10), evaluate=False),"
        " log(exp(p), exp(5), evaluate=False)))"
    ),
]


def run(M, c):
    ns = public(M)
    ns.update(x=M.Symbol("x"), p=M.Symbol("p", positive=True))
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    if isinstance(v, tuple):
        return repr(tuple(M.srepr(a) for a in v))
    return M.srepr(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)
