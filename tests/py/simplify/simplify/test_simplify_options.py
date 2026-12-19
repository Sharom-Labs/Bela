"""simplify with a custom measure, nsimplify with a tolerance >= 1 and
Poly.simplify, against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "simplify((x + 1)/(x + sin(x)**2 + cos(x)**2), measure=lambda e: len(str(e)))",
    "simplify((x + 1)/(x + sin(x)**2 + cos(x)**2), measure=lambda e: -count_ops(e))",
    "simplify(Eq(sin(x)**2 + cos(x)**2, 1), measure=lambda e: len(str(e)))",
    "simplify(Eq(sin(x)**2 + cos(x)**2, 1), measure=lambda e: -count_ops(e))",
    "simplify(exp(2*x)/exp(x), measure=lambda e: count_ops(e))",
    "nsimplify(33.33, tolerance=1, rational=True)",
    "nsimplify(0.5 + 2.75*x, tolerance=2, rational=True)",
    "Poly(x**2).simplify()",
    "(Poly(x**2).simplify() - x**2).simplify()",
]


def run(M, c):
    ns = public(M)
    ns["x"] = M.Symbol("x")
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    return repr(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)
