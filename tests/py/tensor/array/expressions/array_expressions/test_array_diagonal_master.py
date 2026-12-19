"""Master #30132: vector replacement must remap surviving diagonal axes."""

import pytest
import sympy_bela.sympy as S
from sympy_bela.sympy.combinatorics import Permutation
from sympy_bela.sympy.matrices.expressions.diagonal import DiagMatrix
from sympy_bela.sympy.tensor.array.expressions.array_expressions import (
    OneArray,
    _array_contraction,
    _array_diagonal,
    _array_tensor_product,
    _permute_dims,
)
from sympy_bela.sympy.tensor.array.expressions.from_array_to_matrix import (
    _array_diag2contr_diagmatrix,
    convert_array_to_matrix,
)


def diagonal_cases():
    a = S.MatrixSymbol("A", 2, 2)
    b = S.MatrixSymbol("B", 2, 2)
    x = S.MatrixSymbol("x", 2, 1)
    i = S.Identity(2)
    j = S.Identity(1)
    unit = _array_contraction(
        _array_tensor_product(i, OneArray(1), j, DiagMatrix(x)), (0, 5)
    )
    remap = _array_contraction(
        _array_tensor_product(i, OneArray(1), a, b, DiagMatrix(x)), (1, 7)
    )
    reorder = _array_diagonal(
        _array_contraction(
            _array_tensor_product(i, OneArray(1), a, DiagMatrix(x.T)), (4, 6)
        ),
        (1, 3),
    )
    return [
        (
            _array_diagonal(_array_tensor_product(i, x, j), (0, 2), (3, 5)),
            _array_diagonal(unit, (1, 3)),
        ),
        (
            _array_diagonal(_array_tensor_product(i, x, a, b), (1, 2), (5, 6)),
            _array_diagonal(remap, (3, 4)),
        ),
        (
            _array_diagonal(_array_tensor_product(i, x.T, a), (1, 4), (3, 5)),
            _permute_dims(reorder, Permutation(2, 3)),
        ),
        (_array_diagonal(_array_tensor_product(i, x.T, a), (3, 5), (1, 4)), reorder),
    ]


@pytest.mark.parametrize("expression,expected", diagonal_cases())
def test_diagonal_replacement_retains_axis_meaning(expression, expected):
    result = _array_diag2contr_diagmatrix(expression)
    assert result == expected
    assert result.shape == expression.shape
    assert result.as_explicit() == expression.as_explicit()
    converted = convert_array_to_matrix(expression)
    explicit = converted.as_explicit()
    assert S.flatten(explicit.tolist()) == S.flatten(expression.as_explicit().tolist())
