"""Orthogonal polynomials as sums (``rewrite(Sum)``) at orders SymPy's own
tests do not cover, and ``factorial``/``catalan`` as products, against
SymPy. Results hold dummies, so they compare by ``str``."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "jacobi(-2, a, b, x).rewrite(Sum)",
    "jacobi(r, a, b, x).rewrite(Sum)",
    "laguerre(r, x).rewrite(Sum)",
    "chebyshevt_root(n, k).rewrite(Sum)",
    "(x*hermite(n, x)).rewrite(Sum)",
    "factorial(x).rewrite(Product)",
    "catalan(k).rewrite(Product)",
    "catalan(x).rewrite(Product)",
]


def run(M, c):
    ns = public(M)
    ns.update(
        x=M.Symbol("x"),
        a=M.Symbol("a"),
        b=M.Symbol("b"),
        m=M.Symbol("m"),
        n=M.Symbol("n"),
        k=M.Symbol("k", integer=True, nonnegative=True),
        q=M.Symbol("q", negative=True),
        r=M.Symbol("r", integer=False),
    )
    try:
        v = eval(c, ns)
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"
    return type(v).__name__ + " | " + str(v)


@pytest.mark.parametrize("src", CASES)
def test_same_as_sympy(src):
    assert run(sympy_bela, src) == run(sympy, src)
