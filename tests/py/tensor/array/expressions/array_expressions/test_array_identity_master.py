"""Master #30132: identities preserve their surviving axes and permutations."""

import pytest
import sympy_bela.sympy as S
from sympy_bela.sympy.tensor.array.expressions.array_expressions import (
    ArrayContraction,
    OneArray,
    _array_contraction,
    _array_tensor_product,
)
from sympy_bela.sympy.tensor.array.expressions.from_array_to_matrix import (
    convert_array_to_matrix,
    identify_removable_identity_matrices,
    remove_identity_matrices,
)


@pytest.mark.parametrize(
    "order,groups",
    [
        ("IMN", ((0, 3),)),
        ("MIN", ((3, 5),)),
        ("MNI", ((1, 4),)),
        ("MI", ((1, 2),)),
        ("IMIN", ((0, 3), (4, 7))),
        ("MINI", ((1, 2), (5, 6))),
        ("IIMN", ((0, 4), (2, 6))),
        ("MIIN", ((1, 2), (5, 6))),
    ],
)
def test_identity_removal_free_axis_permutation(order, groups):
    m = S.MatrixSymbol("M", 2, 2)
    n = S.MatrixSymbol("N", 2, 2)
    args = {"M": m, "N": n, "I": S.Identity(2)}
    expression = _array_contraction(
        _array_tensor_product(*(args[c] for c in order)), *groups
    )
    result, removed = remove_identity_matrices(expression)
    assert removed == []
    converted_expression = convert_array_to_matrix(expression)
    assert S.ImmutableDenseNDimArray(
        converted_expression.as_explicit()
    ) == S.ImmutableDenseNDimArray(expression.as_explicit())
    substitutions = {m: S.Matrix([[2, 3], [5, 7]]), n: S.Matrix([[11, 13], [17, 19]])}
    direct = S.ImmutableDenseNDimArray(expression.as_explicit()).subs(substitutions)
    converted = S.ImmutableDenseNDimArray(result.as_explicit()).subs(substitutions)
    assert converted.shape == direct.shape
    assert converted == direct


def test_identity_single_axis_sum_becomes_ones():
    expression = ArrayContraction(S.Identity(2), (0,))
    result = identify_removable_identity_matrices(expression)
    assert result == OneArray(2)
    assert convert_array_to_matrix(expression) == OneArray(2)
    assert result.as_explicit() == expression.as_explicit()
