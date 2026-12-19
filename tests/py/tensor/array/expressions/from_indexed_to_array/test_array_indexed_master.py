"""Master #30132: summing a subset of diagonal groups keeps coordinates."""

import sympy_bela.sympy as S
from sympy_bela.sympy.tensor.array.expressions.array_expressions import (
    ArraySymbol,
    _array_contraction,
    _array_diagonal,
    _array_tensor_product,
)
from sympy_bela.sympy.tensor.array.expressions.from_indexed_to_array import (
    convert_indexed_to_array,
)


def indexed_cases():
    m = S.MatrixSymbol("M", 2, 2)
    n = S.MatrixSymbol("N", 2, 2)
    i, j = S.symbols("i j")
    return [
        (
            S.Sum(m[i, j] ** 2, (j, 0, 1)),
            _array_diagonal(
                _array_contraction(_array_tensor_product(m, m), (1, 3)), (0, 1)
            ),
            [m[0, 0] ** 2 + m[0, 1] ** 2, m[1, 0] ** 2 + m[1, 1] ** 2],
        ),
        (
            S.Sum(m[i, i] * n[j, j] * m[i, j], (i, 0, 1)),
            _array_diagonal(
                _array_contraction(_array_tensor_product(m, m, n), (0, 1, 2)), (0, 1, 2)
            ),
            [
                n[0, 0] * (m[0, 0] ** 2 + m[1, 1] * m[1, 0]),
                n[1, 1] * (m[0, 0] * m[0, 1] + m[1, 1] ** 2),
            ],
        ),
    ]


def test_sum_over_subset_of_diagonals():
    for expression, expected, entries in indexed_cases():
        result = convert_indexed_to_array(expression)
        assert result == expected
        assert result.shape == (2,)
        for actual, value in zip(result.as_explicit(), entries):
            assert S.expand(actual - value) == 0


def test_nested_diagonal_outputs_can_be_diagonalized_again():
    a = ArraySymbol("A", (2, 2, 2, 2))
    result = _array_diagonal(_array_diagonal(a, (0, 1), (2, 3)), (0, 1))
    assert result == _array_diagonal(a, (0, 1, 2, 3))
    assert result.shape == (2,)
    assert list(result.as_explicit()) == [a[0, 0, 0, 0], a[1, 1, 1, 1]]
    b = ArraySymbol("B", (2,) * 6)
    result = _array_diagonal(_array_diagonal(b, (0, 1), (2, 3), (4, 5)), (0, 2))
    expected = _array_diagonal(b, (2, 3), (0, 1, 4, 5))
    assert result == expected
    assert result.shape == (2, 2)
    assert result.as_explicit() == expected.as_explicit()


def test_invalid_requested_first_indices_are_all_removed():
    m = S.MatrixSymbol("M", 2, 2)
    n = S.MatrixSymbol("N", 2, 2)
    i, j, k, l = S.symbols("i j k l")
    expression = S.Sum(m[i, j] * n[j, k], (j, 0, 1))
    expected = convert_indexed_to_array(expression, first_indices=[k])
    assert convert_indexed_to_array(expression, first_indices=[l, j, k]) == expected
    assert convert_indexed_to_array(expression, first_indices=[k, l]) == expected
