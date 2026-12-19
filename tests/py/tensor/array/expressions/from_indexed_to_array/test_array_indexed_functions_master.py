"""Master #30132: scalar and indexed powers/functions preserve meaning."""

import pytest
import sympy_bela.sympy as S
from sympy_bela.sympy.tensor.array.expressions.from_indexed_to_array import (
    convert_indexed_to_array,
)


@pytest.mark.parametrize("expression", [S.Symbol("x") ** 2, S.sin(S.Symbol("x"))])
def test_scalar_expression_stays_scalar(expression):
    assert convert_indexed_to_array(expression) == expression


@pytest.mark.parametrize("exponent", [S.Integer(-1), S.Rational(1, 2), S.Symbol("p")])
def test_indexed_power_is_elementwise(exponent):
    a = S.MatrixSymbol("A", 2, 2)
    i, j = S.symbols("i j")
    result = convert_indexed_to_array(a[i, j] ** exponent)
    assert result.shape == (2, 2)
    explicit = result.as_explicit()
    for row in range(2):
        for col in range(2):
            assert explicit[row, col] == a[row, col] ** exponent


def test_index_dependent_exponent_is_not_silently_scalar():
    a = S.MatrixSymbol("A", 2, 2)
    i, j = S.symbols("i j")
    with pytest.raises(
        NotImplementedError, match="exponent depending on the array indices"
    ):
        convert_indexed_to_array(a[i, j] ** i)


def test_multivariate_function_is_not_silently_unary():
    a = S.MatrixSymbol("A", 2, 2)
    i, j = S.symbols("i j")
    f = S.Function("f")
    with pytest.raises(NotImplementedError, match="multi-argument function"):
        convert_indexed_to_array(f(a[i, j], a[j, i]))
