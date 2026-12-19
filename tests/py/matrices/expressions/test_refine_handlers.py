"""Standalone matrix refiners honor global assumptions without traversal."""

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.assumptions import assuming
from sympy_bela.sympy.matrices.expressions.determinant import refine_Determinant
from sympy_bela.sympy.matrices.expressions.inverse import refine_Inverse
from sympy_bela.sympy.matrices.expressions.matmul import refine_MatMul
from sympy_bela.sympy.matrices.expressions.transpose import refine_Transpose


def test_handlers_read_and_release_global_assumptions():
    a = s.MatrixSymbol("A", 2, 2)
    det = s.Determinant(a)
    product = s.MatMul(a, s.Transpose(a))
    assert refine_Determinant(det, True) == det
    with assuming(s.Q.singular(a)):
        assert refine_Determinant(det, True) == 0
    assert refine_Determinant(det, True) == det
    with assuming(s.Q.orthogonal(a)):
        # Orthogonality cancels A*A.T but does not fix the sign of det(A).
        assert refine_Determinant(det, True) == det
        assert refine_MatMul(product, True) == s.Identity(2)
    assert refine_MatMul(product, True) == product


def test_inverse_and_transpose_query_the_input_not_its_argument():
    a = s.MatrixSymbol("A", 2, 2)
    inverse = s.Inverse(a)
    transpose = s.Transpose(a)
    assert refine_Inverse(inverse, s.Q.orthogonal(inverse)) == a.T
    assert refine_Inverse(inverse, s.Q.unitary(inverse)) == a.adjoint()
    assert refine_Inverse(a, s.Q.orthogonal(a)) == a
    assert refine_Transpose(transpose, s.Q.symmetric(transpose)) == a
    with pytest.raises(ValueError, match="Inverse of singular matrix A"):
        refine_Inverse(inverse, s.Q.singular(inverse))


def test_no_matrix_factors_is_an_index_error_not_a_panic():
    with pytest.raises(IndexError, match="list index out of range"):
        refine_MatMul(s.Symbol("x"), True)
