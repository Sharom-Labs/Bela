"""Sums of noncommutative products keep the factors in order (the
``as_independent`` of a product stops at the first dependent
noncommutative factor), and the condition of a delta sum is
``Interval(a, b).as_relational`` (open at an infinite end): against
SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "Sum(A*B**n, (n, 1, M)).doit()",
    "Sum(B**n*A, (n, 1, M)).doit()",
    "Sum(B**n*A*B**n, (n, 1, M)).doit()",
    "Sum(A*n*B, (n, 1, M)).doit()",
    "Sum(2*A*B**n*C, (n, 1, M)).doit()",
    "Sum(B**n*A, (n, 1, 3)).doit()",
    "Sum(KroneckerDelta(x, y), (x, 0, oo)).doit()",
    "Sum(KroneckerDelta(x, y), (x, -oo, 0)).doit()",
    "Sum(KroneckerDelta(x, y), (x, 1, 3)).doit()",
    "Sum(x*KroneckerDelta(x, y), (x, 1, z)).doit()",
]


def run(M, src):
    ns = public(M)
    ns.update(
        x=M.Symbol("x"),
        y=M.Symbol("y"),
        z=M.Symbol("z"),
        n=M.Symbol("n"),
        M=M.Symbol("M", integer=True, positive=True),
        A=M.Symbol("A", commutative=False),
        B=M.Symbol("B", commutative=False),
        C=M.Symbol("C", commutative=False),
    )
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_sum_order_and_delta_bounds(src):
    assert run(sympy_bela, src) == run(sympy, src)
