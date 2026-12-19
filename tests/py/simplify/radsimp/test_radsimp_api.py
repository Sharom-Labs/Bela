"""rcollect, fraction_expand, collect(distribute_order_term=False) and
_unevaluated_Add, against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "rcollect(x*(a*y + b*y) + x*z*(c*y + y), x, y)",
    "fraction_expand((x + y)*y/x)",
    "numer_expand((x + y)*(y + 1)/(x + 1))",
    "denom_expand((x + y)/((x + 1)*(y + 1)))",
    "collect(a*x + b*x + c*x**2 + d*x**2 + O(x**3), x, distribute_order_term=False)",
    "collect(sin(a + b).series(b, 0, 6), [sin(a), cos(a)], distribute_order_term=False)",
    "collect(t + t*x + x**2 + O(x**3), t, distribute_order_term=False)",
    "_unevaluated_Add(2*x, Mul(-2, y + z, evaluate=False))",
    "_unevaluated_Add(x, S(1), x + 2)",
    "expand_denom((x + y)/((x + 1)*(y + 1)))",
]


def run(M, c):
    rad = __import__(M.__name__ + ".simplify.radsimp", fromlist=["*"])
    ns = public(M)
    ns.update(public(rad, "__"))
    ns.update(zip("abcdtxyz", M.symbols("a b c d t x y z")))
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    return M.srepr(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)
