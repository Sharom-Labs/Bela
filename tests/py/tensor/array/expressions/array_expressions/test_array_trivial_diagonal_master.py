"""Master #30132: trivial diagonal groups survive reconstruction."""

import pytest
from sympy_bela.sympy.tensor.array.expressions.array_expressions import (
    ArrayDiagonal,
    ArraySymbol,
    _array_diagonal,
    _permute_dims,
)


def trivial_diagonal_cases():
    a = ArraySymbol("A", (2, 3))
    b = ArraySymbol("B", (2, 3, 3))
    return [
        (ArrayDiagonal(a, (0,), allow_trivial_diags=True), _permute_dims(a, [1, 0])),
        (
            ArrayDiagonal(b, (1, 2), (0,), allow_trivial_diags=True),
            _permute_dims(_array_diagonal(b, (1, 2)), [1, 0]),
        ),
    ]


@pytest.mark.parametrize("expression,expected", trivial_diagonal_cases())
def test_trivial_diagonal_doit(expression, expected):
    assert expression.doit() == expected
    assert expression.doit(deep=False) == expected


@pytest.mark.parametrize("expression,expected", trivial_diagonal_cases())
def test_trivial_diagonal_explicit(expression, expected):
    assert expression.as_explicit() == expected.as_explicit()
