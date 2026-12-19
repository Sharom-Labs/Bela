"""Master #30132: repeated identities retain nontrivial diagonal axes."""

import pytest
import sympy_bela.sympy as S
from sympy_bela.sympy.combinatorics import Permutation
from sympy_bela.sympy.tensor.array.expressions.array_expressions import (
    _array_contraction,
    _array_diagonal,
    _array_tensor_product,
    _permute_dims,
)
from sympy_bela.sympy.tensor.array.expressions.from_array_to_matrix import (
    _array_contraction_to_diagonal_multiple_identity,
    convert_array_to_matrix,
    identify_hadamard_products,
)


def test_hadamard_recognition_preserves_permuted_expression():
    a = S.MatrixSymbol("A", 2, 2)
    expression = _permute_dims(_array_tensor_product(a, S.Identity(2)), [0, 2, 1, 3])
    assert identify_hadamard_products(expression) == expression


def embedding_cases():
    a = S.MatrixSymbol("A", 2, 2)
    i = S.Identity(2)
    return [
        (
            _array_contraction(_array_tensor_product(a, i, i), (0, 1, 3, 5)),
            S.HadamardProduct(i, a.T),
        ),
        (
            _array_contraction(_array_tensor_product(a, i, i), (1, 2, 4)),
            _permute_dims(
                _array_diagonal(_array_tensor_product(a, i), (1, 2)), Permutation(1, 2)
            ),
        ),
        (
            _array_contraction(
                _array_tensor_product(i, i, i, i, a), (1, 2, 8), (5, 6, 9)
            ),
            _permute_dims(
                _array_diagonal(_array_tensor_product(a, i, i), (0, 2), (1, 4)),
                Permutation(0, 2, 3, 1),
            ),
        ),
    ]


@pytest.mark.parametrize("expression,expected", embedding_cases())
def test_embedding_retains_every_nontrivial_axis(expression, expected):
    intermediate, removed = _array_contraction_to_diagonal_multiple_identity(expression)
    assert removed == []
    assert intermediate.shape == expression.shape
    assert intermediate.as_explicit() == expression.as_explicit()
    result = convert_array_to_matrix(expression)
    assert result == expected
    assert result.shape == expression.shape
    assert S.ImmutableDenseNDimArray(result.as_explicit()) == S.ImmutableDenseNDimArray(
        expression.as_explicit()
    )
