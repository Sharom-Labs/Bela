"""MatMul.expand distributing over a sum: SymPy expands until nothing
changes, so a distributed term with an explicit matrix takes in its
scalars (3*A*(B + C) has the term A*(3*B))."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "3*A*(B + C)",
    "2*(A + C)*(B + D)",
    "n*A*(C + B)*2",
    "(A + B)*(C + D)",
    "MatMul(2, A, MatAdd(B, C, D))",
    "2*(B + C)",
    "2*A*B",
    "A*B*2",
]


def run(M, src):
    ns = public(M)
    n = M.Symbol("n", integer=True)
    ns.update(
        n=n,
        A=M.MatrixSymbol("A", 3, 3),
        C=M.MatrixSymbol("C", 3, 3),
        B=M.Matrix([[0, n, 0], [-1, 0, 0], [0, 0, 2]]),
        D=M.Matrix([[1, 2, 3], [4, 5, 6], [7, 8, n]]),
    )
    try:
        return M.srepr(eval(src, ns).expand())
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}"


@pytest.mark.parametrize("src", CASES)
def test_expand_explicit_terms(src):
    assert run(sympy_bela, src) == run(sympy, src)
