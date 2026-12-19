"""Explicit matrix Abs is elementwise and keeps the matrix representation."""

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.matrices.expressions.matmul import merge_explicit


@pytest.mark.parametrize(
    ("constructor", "expected_type"),
    [
        (s.Matrix, s.ImmutableMatrix),
        (s.ImmutableMatrix, s.ImmutableMatrix),
        (s.SparseMatrix, s.ImmutableSparseMatrix),
        (s.ImmutableSparseMatrix, s.ImmutableSparseMatrix),
    ],
)
def test_explicit_matrix_absolute_values(constructor, expected_type):
    x = s.Symbol("x")
    source = constructor([[-2, 0], [3 + 4 * s.I, x]])
    result = s.Abs(source)
    assert type(result) is expected_type
    assert result == expected_type([[2, 0], [5, s.Abs(x)]])
    assert s.Abs(constructor(2, 0, [])).shape == (2, 0)


def test_absolute_matrix_is_available_to_determinant_and_product():
    entries = [[1, 2], [3, 4]]
    assert s.det(s.Abs(s.Matrix(entries))) == -2
    permutation = s.ImmutableMatrix([[0, 1], [1, 0]])
    product = merge_explicit(s.MatMul(s.Abs(s.ImmutableMatrix(entries)), permutation))
    assert product.args == (s.ImmutableMatrix([[2, 1], [4, 3]]),)
