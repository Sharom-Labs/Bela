"""Hermitian checks simplify conjugate differences, not just expand them.

Fuzz campaign 4 found that ff(0, k) was rejected before Cholesky even
though SymPy simplifies its difference with its conjugate to zero.
"""

import pytest
import sympy
import sympy_bela.sympy as sympy_bela


@pytest.mark.parametrize("size", [1, 2, 3])
def test_combinatorial_diagonal_hermitian_and_decompositions(size):
    def run(M):
        k = M.Symbol("k", integer=True)
        a = M.eye(size)
        a[0, 0] = M.ff(0, k)
        return a.is_hermitian, str(a.cholesky()), str(a.LDLdecomposition())

    assert run(sympy_bela) == run(sympy)
