"""DiagMatrix's explicit container is mutable in both 1.14 and master."""

import sympy_bela.sympy as S
from sympy_bela.sympy.matrices.expressions.diagonal import DiagMatrix


def test_diagonal_explicit_matrix_is_fresh_and_mutable():
    vector = S.ImmutableDenseMatrix([3, 5])
    expression = DiagMatrix(vector)
    explicit = expression.as_explicit()
    assert type(explicit) is S.MutableDenseMatrix
    assert explicit == S.Matrix([[3, 0], [0, 5]])
    explicit[0, 0] = 7
    assert explicit[0, 0] == 7
    assert vector[0, 0] == 3
    assert expression.as_explicit() == S.Matrix([[3, 0], [0, 5]])
