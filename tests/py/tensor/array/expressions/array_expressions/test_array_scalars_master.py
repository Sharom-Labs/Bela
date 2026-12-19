"""Master #30132: scalar array conversions stay commutative scalars."""

import sympy_bela.sympy as S
from sympy_bela.sympy.tensor.array.expressions.array_expressions import (
    ArrayAdd,
    ArrayElementwiseApplyFunc,
    ArraySymbol,
    _array_contraction,
    _array_tensor_product,
)
from sympy_bela.sympy.tensor.array.expressions.from_array_to_matrix import (
    _a2m_tensor_product,
    convert_array_to_matrix,
)


def scalar_function_case():
    x = S.MatrixSymbol("X", 2, 2)
    d = S.Symbol("d")
    scalar = ArrayElementwiseApplyFunc(
        S.Lambda(d, -1 / d**2), _array_contraction(x, (0, 1))
    )
    return x, scalar


def test_rank_zero_function_is_scalar():
    x, scalar = scalar_function_case()
    result = convert_array_to_matrix(scalar)
    assert result == -(S.Trace(x) ** (-2))
    assert result.is_commutative is True


def test_rank_zero_function_coefficient_in_matrix_contraction():
    x, scalar = scalar_function_case()
    i = S.Identity(2)
    expression = _array_contraction(
        _array_tensor_product(S.Rational(1, 2), scalar, i, i), (1, 3)
    )
    result = convert_array_to_matrix(expression)
    assert result == -S.Rational(1, 2) * S.Trace(x) ** (-2) * i
    assert result.subs(x, S.Matrix([[2, 3], [5, 7]])).doit().as_explicit() == S.Matrix(
        [[-S.Rational(1, 162), 0], [0, -S.Rational(1, 162)]]
    )


def test_rank_zero_function_in_direct_tensor_product():
    x, scalar = scalar_function_case()
    result = _a2m_tensor_product(scalar, S.Identity(2))
    assert result == -(S.Trace(x) ** (-2)) * S.Identity(2)


def test_scalar_array_add_is_plain_add():
    x = S.MatrixSymbol("X", 2, 2)
    y = S.MatrixSymbol("Y", 2, 2)
    expression = ArrayAdd(_array_contraction(x, (0, 1)), _array_contraction(y, (0, 1)))
    assert convert_array_to_matrix(expression) == S.Trace(x) + S.Trace(y)


def test_scalar_factor_preserves_plain_array_shape():
    a = ArraySymbol("A", (2, 3, 4))
    result = _a2m_tensor_product(S.Integer(2), a)
    assert result == _array_tensor_product(S.Integer(2), a)
    assert result.shape == a.shape
    assert result.as_explicit() == _array_tensor_product(S.Integer(2), a).as_explicit()


def test_a2m_preserves_scalar_multiplication():
    assert _a2m_tensor_product(S.Integer(2), S.Integer(3)) == 6
