"""Assorted matrix-expression behavior (``powsimp`` of a ``MatMul``, ...):
against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

CASES = [
    "powsimp(OneMatrix(n, n)**(n - 1)*OneMatrix(n, n))",
    "powsimp(x**2*x*A)",
    "powsimp(A*B)",
    "OneMatrix(n, n)**n",
    "MatrixSlice(A, (0, 2), (1, 3)).func(*MatrixSlice(A, (0, 2), (1, 3)).args)",
    "MatrixSlice(A, Tuple(0, 2, 1), Tuple(1, 3, 1))",
]


def run(M, src):
    n = M.Symbol("n", integer=True, positive=True)
    ns = public(M)
    ns.update(
        n=n,
        x=M.Symbol("x"),
        A=M.MatrixSymbol("A", n, n),
        B=M.MatrixSymbol("B", n, n),
    )
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("src", CASES)
def test_matexpr_misc(src):
    assert run(sympy_bela, src) == run(sympy, src)
