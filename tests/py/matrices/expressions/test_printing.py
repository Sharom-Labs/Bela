"""Matrix expressions printed as SymPy prints them: ``str``, ``srepr``,
LaTeX and the pretty printer (ASCII and Unicode)."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from module_namespace import public

EXPRS = [
    "A",
    "A + B",
    "A - B",
    "2*A - 3*B",
    "x*A + B",
    "A*B",
    "-A*B",
    "-2*A",
    "I*A",
    "-I*A",
    "(x + 1)*A",
    "A*B + C*D",
    "(A + B)*C",
    "A**2",
    "A**-1",
    "(A*B)**-1",
    "(A + B)**2",
    "A**n",
    "A.T",
    "(A*B).T",
    "Transpose(A*B)",
    "(A + B).T",
    "Adjoint(A)",
    "Adjoint(A*B)",
    "Inverse(A + B)",
    "Identity(n)",
    "ZeroMatrix(n, n)",
    "OneMatrix(n, n)",
    "Trace(A)",
    "Trace(A*B)",
    "Determinant(A)",
    "Determinant(Matrix([[1, 2], [3, 4]]))",
    "A[0, 1]",
    "A[i, j]",
    "(A + B)[i, j]",
    "A[0, 1]*B[1, 0]",
    "A[:2, 1:]",
    "HadamardProduct(A, B)",
    "HadamardProduct(A*B, C)",
    "HadamardPower(A, 2)",
    "HadamardPower(A, n + 1)",
    "KroneckerProduct(A, B)",
    "KroneckerProduct(A + B, C)",
    "Matrix([[1, 2], [3, 4]])*A",
    "A*Matrix([[x, y], [y, x]])",
    "BlockMatrix([[A, B], [C, D]])",
    "DotProduct(MatrixSymbol('v', 3, 1), MatrixSymbol('w', 3, 1))",
    "MatrixSymbol('X_a', 2, 2)",
    "Identity(n)[i, j]",
]


def _ns(M):
    ns = public(M)
    for name in (
        "Transpose",
        "Adjoint",
        "Inverse",
        "HadamardProduct",
        "HadamardPower",
        "KroneckerProduct",
        "BlockMatrix",
        "DotProduct",
        "OneMatrix",
    ):
        ns[name] = getattr(M.matrices.expressions, name, None) or getattr(M, name)
    ns["x"], ns["y"] = M.symbols("x y")
    ns["i"], ns["j"] = M.symbols("i j")
    n = M.Symbol("n", integer=True, positive=True)
    ns["n"] = n
    for name in "ABCD":
        ns[name] = M.MatrixSymbol(name, n, n)
    return ns


def printed(M, src, how):
    e = eval(src, _ns(M))
    if how == "str":
        return str(e)
    if how == "srepr":
        return M.srepr(e)
    if how == "latex":
        return M.latex(e)
    return M.pretty(e, use_unicode=how == "unicode")


@pytest.mark.parametrize("how", ["str", "srepr", "latex", "ascii", "unicode"])
@pytest.mark.parametrize("src", EXPRS)
def test_printed_as_sympy(src, how):
    assert printed(sympy_bela, src, how) == printed(sympy, src, how)
