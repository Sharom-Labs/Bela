"""Evaluation must flatten new tensor products before extracting coefficients."""

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.tensor.tensor import (
    TensAdd,
    TensMul,
    TensorHead,
    TensorIndexType,
    get_dummy_indices,
    tensor_indices,
)


@pytest.mark.parametrize(
    "coefficient", [2, -3, s.Rational(2, 3), s.I, s.Symbol("c") + 1]
)
@pytest.mark.parametrize("reverse", [False, True])
def test_evaluated_nested_products_collect_coefficients(coefficient, reverse):
    space = TensorIndexType("V", dim=3)
    i, j = tensor_indices("i j", space)
    vector = TensorHead("K", [space])
    inner = TensAdd(2, -2, coefficient * vector(i) * vector(-i))
    factors = [vector(j), inner]
    if reverse:
        factors.reverse()
    expression = TensMul(*factors)
    result = expression.doit()
    expected = (
        coefficient * vector(i) * vector(-i) * vector(j)
        if reverse
        else coefficient * vector(j) * vector(i) * vector(-i)
    )
    assert result == expected
    assert result.coeff == coefficient
    assert result.doit() == result
    assert all(not isinstance(arg, TensMul) for arg in result.args)
    assert result.get_free_indices() == [j]
    assert len(get_dummy_indices(result)) == 2


def test_shallow_evaluation_does_not_evaluate_child_sum():
    space = TensorIndexType("V", dim=3)
    i, j = tensor_indices("i j", space)
    vector = TensorHead("K", [space])
    inner = TensAdd(2, -2, 2 * vector(i) * vector(-i))
    expression = TensMul(vector(j), inner)
    shallow = expression.doit(deep=False)
    assert inner in shallow.args
    assert shallow.doit() == 2 * vector(j) * vector(i) * vector(-i)


@pytest.mark.parametrize("coefficient", [0, 1, -1])
def test_zero_and_unit_coefficients(coefficient):
    space = TensorIndexType("V", dim=3)
    i, j = tensor_indices("i j", space)
    vector = TensorHead("K", [space])
    inner = TensAdd(2, -2, coefficient * vector(i) * vector(-i))
    result = TensMul(vector(j), inner).doit()
    assert result == coefficient * vector(j) * vector(i) * vector(-i)


@pytest.mark.parametrize("dimension", [2, 3, 4])
def test_independent_component_values_and_coefficient(dimension):
    space = TensorIndexType("V", dim=dimension)
    i, j = tensor_indices("i j", space)
    vector = TensorHead("K", [space])
    values = [(-1) ** k * (k + 2) for k in range(dimension)]
    norm_squared = sum(value * value for value in values)
    inner = TensAdd(7, -7, 3 * vector(i) * vector(-i))
    result = TensMul(vector(j), inner).doit()
    replacements = {vector(i): values, space: s.eye(dimension)}
    expected = s.Array([3 * norm_squared * value for value in values])
    assert result.replace_with_arrays(replacements, [j]) == expected
    assert result.coeff == 3


@pytest.mark.parametrize("dimension", [2, 3, 4])
def test_evaluated_products_keep_independent_dummy_contractions(dimension):
    space = TensorIndexType("V", dim=dimension)
    i, j, k = tensor_indices("i j k", space)
    first = TensorHead("A", [space])
    second = TensorHead("B", [space])
    left = TensAdd(1, -1, 2 * first(i) * first(-i))
    right = TensAdd(3, -3, 3 * second(i) * second(-i))
    result = TensMul(left, first(j), right).doit()
    assert result == 6 * first(i) * first(-i) * first(j) * second(k) * second(-k)
    assert result.coeff == 6
    assert len(get_dummy_indices(result)) == 4
    assert result.get_free_indices() == [j]
    a_values = list(range(1, dimension + 1))
    b_values = list(range(4, dimension + 4))
    scale = 6 * sum(v * v for v in a_values) * sum(v * v for v in b_values)
    replacements = {first(i): a_values, second(i): b_values, space: s.eye(dimension)}
    assert result.replace_with_arrays(replacements, [j]) == s.Array(
        [scale * value for value in a_values]
    )
