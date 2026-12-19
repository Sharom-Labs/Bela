"""Master #30132: diagonal flattening and safe contraction-chain splitting."""

import pytest
import sympy_bela.sympy as S
from sympy_bela.sympy.tensor.array.expressions.array_expressions import (
    ArrayContraction,
    ArrayDiagonal,
    ArraySymbol,
    ArrayTensorProduct,
)


@pytest.mark.parametrize("group", [(0, 1), (0, 3)])
def test_flatten_contraction_of_diagonal(group):
    a = ArraySymbol("A", (2, 2, 2))
    b = ArraySymbol("B", (2, 2))
    d = ArrayDiagonal(ArrayTensorProduct(a, b), (0, 3))
    expression = ArrayContraction(d, group)
    flattened = expression.flatten_contraction_of_diagonal()
    assert flattened.shape == expression.shape
    assert flattened.as_explicit() == expression.as_explicit()


@pytest.mark.parametrize("case", range(4))
def test_split_preserves_boundary_vector_axes(case):
    a = S.MatrixSymbol("A", 2, 2)
    b = S.MatrixSymbol("b", 2, 1)
    c = S.MatrixSymbol("c", 2, 1)
    c3 = S.MatrixSymbol("c", 3, 1)
    s3 = S.MatrixSymbol("s", 1, 3)
    d3 = S.MatrixSymbol("D", 3, 2)
    r2 = S.MatrixSymbol("r", 1, 2)
    b2 = S.MatrixSymbol("B", 2, 2)
    expressions = [
        ArrayContraction(ArrayTensorProduct(a, b, c), (1, 2, 4)),
        ArrayContraction(ArrayTensorProduct(c3, s3, d3), (0, 3, 4)),
        ArrayContraction(ArrayTensorProduct(b, b, r2), (0, 2, 5)),
        ArrayContraction(ArrayTensorProduct(a, b, b2), (1, 2, 4)),
    ]
    expression = expressions[case]
    split = expression.split_multiple_contractions()
    assert split.shape == expression.shape
    assert split.as_explicit() == expression.as_explicit()


def test_three_slots_are_not_pairwise_matrix_multiplication():
    from sympy_bela.sympy.tensor.array.expressions.from_array_to_matrix import (
        _support_function_tp1_recognize,
    )

    a = S.MatrixSymbol("A", 2, 2)
    b = S.MatrixSymbol("B", 2, 2)
    expression = ArrayContraction(ArrayTensorProduct(a, b), (0, 1, 2))
    result = _support_function_tp1_recognize([(0, 1, 2)], [a, b])
    assert result.shape == expression.shape
    assert result.as_explicit() == expression.as_explicit()


def test_repeated_argument_is_not_a_multiplication_link():
    a = S.MatrixSymbol("a", 2, 1)
    x = S.MatrixSymbol("x", 1, 1)
    expression = ArrayContraction(ArrayTensorProduct(a, x), (1, 2, 3))
    split = expression.split_multiple_contractions()
    assert split.shape == expression.shape
    assert split.as_explicit() == expression.as_explicit()
