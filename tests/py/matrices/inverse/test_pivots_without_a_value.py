"""Pivots with a function that has no value: only a proof can decide these."""

import pytest
import sympy_bela.sympy as sp

b = sp.besselj(0, sp.nan)
one = sp.sin(b) ** 2 + sp.cos(b) ** 2


def test_simplification_decides():
    matrix = sp.Matrix([[one - 1, 1], [1, 2]])
    assert matrix.rank() == 2
    assert sp.simplify(matrix.inv()) == sp.Matrix([[-2, 1], [1, 0]])
    assert matrix.LUsolve(sp.Matrix([1, 2])) == sp.Matrix([0, 1])


def test_singular():
    with pytest.raises(sp.matrices.exceptions.NonInvertibleMatrixError):
        sp.Matrix([[one, 1], [1, 1]]).inv()


def test_undecided():
    matrix = sp.Matrix([[b, 1], [1, 2]])
    for method in ("inv", "rank", "rref"):
        with pytest.raises(ValueError, match="cannot decide"):
            getattr(matrix, method)()
