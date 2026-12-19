"""is_polynomial, is_rational_function, is_algebraic_expr and normal against
SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

EXPRS = [
    "Rational(2)",
    "x",
    "x**2 + 1",
    "x**-1",
    "sqrt(x)",
    "sin(x)",
    "x + sin(y)",
    "2**x",
    "x**y",
    "(x**2 + 1)/(x - 1)",
    "sqrt(2)*x",
    "x**Rational(1, 3) + 1",
    "oo",
    "sin(x)*x",
    "f(x)",
    "(x + 1)**2",
    "nan",
    "x*y**2 + z",
    "1/(x + y)",
    "exp(x)",
    "Abs(x)",
]
METHODS = [
    "is_polynomial()",
    "is_polynomial(x)",
    "is_polynomial(y)",
    "is_polynomial(x, y)",
    "is_rational_function()",
    "is_rational_function(x)",
    "is_algebraic_expr()",
    "is_algebraic_expr(x)",
    "normal()",
]


def run(M, src):
    ns = public(M, "__")
    ns.update({k: M.Symbol(k) for k in "xyz"}, f=M.Function("f"))
    try:
        r = eval(src, ns)
        return r if r is None or isinstance(r, bool) else M.srepr(r)
    except Exception as e:  # noqa: BLE001
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("src", [f"({e}).{m}" for e in EXPRS for m in METHODS])
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)
