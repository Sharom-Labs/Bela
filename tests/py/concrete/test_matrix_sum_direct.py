"""Sums of matrix products over integer limits: SymPy's eval_sum_direct
treats a MatMul as a Mul, summing the factors that depend on the index and
multiplying the others back."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "Sum(A*B, (n, 0, 3))",
    "Sum(B*A, (n, 0, 3))",
    "Sum(A*B*A, (n, 0, 2))",
    "Sum(A*A*B, (n, 1, 2))",
    "Sum(2*A*B, (n, 0, 2))",
    "Sum(A*C, (n, 0, 2))",
    "Sum(A**n*B**n, (n, 1, 3))",
]


def run(M, src):
    ns = public(M)
    n = M.Symbol("n", integer=True)
    ns.update(
        n=n,
        A=M.MatrixSymbol("A", 3, 3),
        C=M.MatrixSymbol("C", 3, 3),
        B=M.Matrix([[0, n, 0], [-1, 0, 0], [0, 0, 2]]),
    )
    try:
        return M.srepr(eval(src, ns).doit())
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_matrix_sum_direct(src):
    assert run(sympy_bela, src) == run(sympy, src)
