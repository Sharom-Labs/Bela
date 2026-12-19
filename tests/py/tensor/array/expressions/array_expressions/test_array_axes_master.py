"""Master #30132: summing an axis removes it, even when its size is one."""

import pytest
import sympy_bela.sympy as S
from sympy_bela.sympy.tensor.array.expressions.array_expressions import (
    ArrayContraction,
    ArraySymbol,
    Reshape,
    _array_contraction,
    _array_tensor_product,
    get_rank,
    get_shape,
)


@pytest.mark.parametrize(
    "shape,groups,expected_shape",
    [
        ((3, 1), ((1,),), (3,)),
        ((2, 1, 3), ((1,),), (2, 3)),
        ((2, 1, 3, 3), ((1,), (2, 3)), (2,)),
        ((1, 1), ((0,), (1,)), ()),
    ],
)
def test_singleton_contraction_preserves_rank(shape, groups, expected_shape):
    a = ArraySymbol("A", shape)
    raw = ArrayContraction(a, *groups)
    result = _array_contraction(a, *groups)
    assert get_shape(result) == get_shape(raw) == expected_shape
    # Direct entry-wise summation is independent of canonical rewriting.
    assert result.as_explicit() == S.tensorcontraction(a.as_explicit(), *groups)


def test_column_contraction_is_reshape():
    k = S.Symbol("k", integer=True, positive=True)
    a = S.MatrixSymbol("a", k, 1)
    result = _array_contraction(a, (1,))
    assert result == Reshape(a, (k,))
    assert result.shape == (k,)


def test_scalar_contraction_retains_all_axes():
    a = S.MatrixSymbol("a", 3, 1)
    b = S.MatrixSymbol("b", 3, 1)
    result = _array_contraction(_array_tensor_product(a, b), (0, 2), (1,), (3,))
    assert get_shape(result) == ()
    assert result.as_explicit() == S.tensorcontraction(
        S.tensorproduct(a.as_explicit(), b.as_explicit()), (0, 2), (1,), (3,)
    )


def test_matrix_element_is_scalar_rank():
    m = S.MatrixSymbol("M", 2, 3)
    assert get_rank(m[0, 1]) == 0
    assert get_shape(m[0, 1]) == ()
