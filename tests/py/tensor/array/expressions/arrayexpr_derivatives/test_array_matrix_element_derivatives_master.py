"""Range- and parent-aware matrix-entry array derivatives (master #25150)."""

import pytest
from sympy_bela.sympy import (
    ImmutableDenseNDimArray,
    Inverse,
    MatrixSymbol,
    Transpose,
    ZeroMatrix,
)
from sympy_bela.sympy.matrices.expressions.matexpr import MatrixElement
from sympy_bela.sympy.matrices.expressions.special import MatrixUnit
from sympy_bela.sympy.tensor.array.expressions.array_expressions import (
    ArraySymbol,
    ZeroArray,
)
from sympy_bela.sympy.tensor.array.expressions.arrayexpr_derivatives import array_derive


def test_matrix_element_gradient_uses_actual_parent():
    m, n = MatrixSymbol("M", 2, 2), MatrixSymbol("N", 2, 2)
    assert array_derive(m[1, 0], m) == MatrixUnit(2, 2, 1, 0)
    # A composite parent must not be treated as the differentiation variable.
    gradient = array_derive(MatrixElement(m * n, 0, 1), m)
    assert gradient.shape == (2, 2)
    assert gradient.as_explicit() == ImmutableDenseNDimArray(
        [[n[0, 1], n[1, 1]], [0, 0]]
    )


def test_matrix_element_transposed_parent_gradient():
    m = MatrixSymbol("M", 2, 3)
    gradient = array_derive(MatrixElement(m.T, 0, 1), m)
    assert gradient.shape == (2, 3)
    assert gradient.as_explicit() == ImmutableDenseNDimArray([[0, 0, 0], [1, 0, 0]])


def test_constant_matrix_derivative_keeps_all_axes():
    variable = ArraySymbol("A", (2, 3, 4))
    for constant in (ZeroMatrix(2, 2), ZeroArray(2, 2)):
        assert array_derive(constant, variable) == ZeroArray(2, 3, 4, 2, 2)


def test_unsupported_matrix_derivative_does_not_recurse():
    variable = ArraySymbol("A", (2, 3, 4))
    with pytest.raises(NotImplementedError, match="^$"):
        array_derive(MatrixUnit(2, 2, 0, 1), variable)


def test_transpose_and_inverse_offsets_follow_variable_rank():
    variable = ArraySymbol("A", (2, 3, 4))
    m = MatrixSymbol("M", 2, 2)
    for expression in (Transpose(m), Inverse(m)):
        assert array_derive(expression, variable) == ZeroArray(2, 3, 4, 2, 2)
