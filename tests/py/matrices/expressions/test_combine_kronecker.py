"""``combine_kronecker``: against SymPy."""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from kronecker_adoptions import EXPRESSION, LEGACY, MASTER

CASES = [
    "combine_kronecker(KroneckerProduct(A, B)*KroneckerProduct(B, A))",
    "combine_kronecker(KroneckerProduct(A, B) + KroneckerProduct(B.T, A.T))",
    "combine_kronecker(C*D)",
    "combine_kronecker(KroneckerProduct(A, B)*KroneckerProduct(A, B))",
]


def run(M, src):
    m, n, x = M.symbols("m n x", integer=True)
    ns = {
        "combine_kronecker": M.matrices.expressions.combine_kronecker,
        "KroneckerProduct": M.KroneckerProduct,
        "A": M.MatrixSymbol("A", m, n),
        "B": M.MatrixSymbol("B", n, m),
        "C": M.MatrixSymbol("C", n, n),
        "D": M.MatrixSymbol("D", m, m),
        "m": m,
        "x": x,
    }
    try:
        return M.srepr(eval(src, ns))
    except Exception as e:  # noqa: BLE001 - compare the error
        return f"ERR {type(e).__name__}: {e}"


@pytest.mark.parametrize("src", CASES)
def test_combine_kronecker(src):
    expected = run(sympy, src)
    if src == EXPRESSION:  # Master #30273, without changing the original input.
        assert expected == LEGACY
        expected = MASTER
    assert run(sympy_bela, src) == expected


@pytest.mark.parametrize("shared_factor", [True, False])
def test_combine_kronecker_preserves_ordinary_matrix_summands(shared_factor):
    m, n = sympy_bela.symbols("m n", integer=True)
    c = sympy_bela.MatrixSymbol("C", n, n)
    d = sympy_bela.MatrixSymbol("D", m, m)
    ordinary = sympy_bela.MatrixSymbol("C2", n * m, n * m)
    kron = sympy_bela.KroneckerProduct
    second = d if shared_factor else d.T
    expression = kron(c, d) + kron(c.T, second) + ordinary
    expected = kron(c + c.T, d) + ordinary if shared_factor else expression
    assert sympy_bela.matrices.expressions.combine_kronecker(expression) == expected
