"""Master #30132: scalar coefficient normalization preserves array shape."""

from sympy_bela.sympy import MatrixSymbol, symbols
from sympy_bela.sympy.matrices.expressions.special import MatrixUnit
from sympy_bela.sympy.tensor.array.expressions.array_expressions import (
    ArrayAdd,
    ArraySymbol,
    ArrayTensorProduct,
    ZeroArray,
    _array_tensor_product,
)


def test_tensor_product_folds_scalar_arguments():
    x, y = symbols("x y")
    a, b = ArraySymbol("A", (2, 3)), ArraySymbol("B", (4,))
    expression = _array_tensor_product(x, a, y, b, 1)
    assert expression == ArrayTensorProduct(x * y, a, b)
    assert expression.shape == (2, 3, 4)
    assert _array_tensor_product(1, a, 1) == a
    assert _array_tensor_product(0, a, b) == ZeroArray(2, 3, 4)
    assert _array_tensor_product(x, y) == x * y
    assert _array_tensor_product() == 1


def test_tensor_product_extracts_matrix_coefficients():
    m, n = MatrixSymbol("M", 2, 3), MatrixSymbol("N", 3, 2)
    expression = _array_tensor_product(2 * m, 3 * n)
    assert expression == ArrayTensorProduct(6, m, n)
    assert expression.shape == (2, 3, 3, 2)


def test_array_sum_collects_and_cancels_tensor_coefficients():
    a = ArraySymbol("A", (2, 3))
    first, second = ArrayTensorProduct(2, a), ArrayTensorProduct(3, a)
    assert ArrayAdd(first, second).doit() == ArrayTensorProduct(5, a)
    assert ArrayAdd(first, ArrayTensorProduct(-2, a)).doit() == ZeroArray(2, 3)


def test_array_sum_absorbs_matrix_unit_coefficients():
    unit = MatrixUnit(2, 3, 1, 2)
    assert ArrayAdd(ArrayTensorProduct(2, unit), unit).doit() == 3 * unit
    assert ArrayAdd(2 * unit, -2 * unit).doit() == ZeroArray(2, 3)


def test_scaled_array_constructor_retains_factor_shape():
    a, b = ArraySymbol("A", (2, 3)), ArraySymbol("B", (2, 3))
    assert ArrayTensorProduct(2 * a).args == (2, a)
    assert ArrayTensorProduct(2 * a).shape == (2, 3)
    assert ArrayAdd(2 * a, b).args == (ArrayTensorProduct(2, a), b)
    assert ArrayAdd(2 * a, b).shape == (2, 3)


def test_explicit_array_sum_normalizes_mixed_matrix_array_representations():
    a = ArraySymbol("A", (2, 3))
    unit = MatrixUnit(2, 3, 1, 2)
    expression = ArrayAdd(a, unit)
    explicit = expression.as_explicit()
    assert type(explicit).__name__ == "ImmutableDenseNDimArray"
    assert explicit.shape == (2, 3)
    for i in range(2):
        for j in range(3):
            assert explicit[i, j] == a[i, j] + int((i, j) == (1, 2))
