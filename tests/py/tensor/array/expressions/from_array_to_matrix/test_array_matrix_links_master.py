"""Master #30132: a multi-slot equality is not a pairwise trace link."""

import pytest
import sympy_bela.sympy as S
from sympy_bela.sympy.tensor.array.expressions.array_expressions import (
    ArrayContraction,
    _array_contraction,
    _array_tensor_product,
)
from sympy_bela.sympy.tensor.array.expressions.from_array_to_matrix import (
    convert_array_to_matrix,
    identify_hadamard_products,
)


@pytest.mark.parametrize(
    "groups,expected", [(((0,),), [5, 7, 9]), (((1,),), [6, 15]), (((0,), (1,)), [21])]
)
def test_row_and_column_sums_contract_only_requested_axes(groups, expected):
    m = S.MatrixSymbol("M", 2, 3)
    expression = ArrayContraction(m, *groups)
    result = convert_array_to_matrix(expression)
    assert not result.has(S.Trace)
    explicit = result.as_explicit().subs(m, S.Matrix([[1, 2, 3], [4, 5, 6]]))
    assert S.flatten(explicit.tolist()) == expected


def test_shared_diagonal_index_is_not_a_hadamard_trace():
    a = S.MatrixSymbol("A", 2, 2)
    b = S.MatrixSymbol("B", 2, 2)
    expression = _array_contraction(
        _array_tensor_product(a, b, S.Identity(2)), (0, 1, 2, 3, 5)
    )
    result = identify_hadamard_products(expression)
    assert not result.has(S.Trace)
    substitutions = {a: S.Matrix([[2, 3], [5, 7]]), b: S.Matrix([[11, 13], [17, 19]])}
    assert S.flatten(result.as_explicit().subs(substitutions).tolist()) == [22, 133]
    assert result.as_explicit() == expression.as_explicit()


def test_multi_slot_contraction_keeps_component_dependence():
    a = S.MatrixSymbol("a", 2, 1)
    x = S.MatrixSymbol("x", 2, 1)
    expression = _array_contraction(
        _array_tensor_product(a, x, S.Identity(2), S.Identity(1)), (0, 2, 5), (1, 3, 7)
    )
    result = convert_array_to_matrix(expression)
    assert not result.has(S.Trace)
    substitutions = {a: S.Matrix([3, 5]), x: S.Matrix([7, 11])}
    direct = expression.as_explicit().subs(substitutions)
    converted = result.as_explicit().subs(substitutions)
    assert S.flatten(direct.tolist()) == S.flatten(converted.tolist()) == [21, 55]
