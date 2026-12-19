"""Hypergeometric sums over (-oo, oo): SymPy drops the closed form when
the two halves' convergence conditions have an empty set of solutions."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "summation(x**y, (y, -oo, oo))",
    "summation(x**y*y**2, (y, -oo, oo))",
    "summation(2**(-Abs(n)), (n, -oo, oo))",
    "summation(x**n/factorial(Abs(n)), (n, -oo, oo))",
]


def run(M, src):
    ns = public(M)
    ns.update(x=M.Symbol("x"), y=M.Symbol("y"), n=M.Symbol("n", integer=True))
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_bi_infinite_hyper(src):
    assert run(sympy_bela, src) == run(sympy, src)
