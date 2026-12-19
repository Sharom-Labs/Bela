"""Master #25150: deferred array derivatives are not scalar expressions."""

import pytest
from sympy_bela.sympy import MatrixSymbol, Trace, symbols
from sympy_bela.sympy.tensor.array.array_derivatives import ArrayDerivative


def test_array_derivative_class_is_not_scalar():
    assert ArrayDerivative.is_scalar is False


@pytest.mark.parametrize(
    "kind", ["scalar", "scalar_by_matrix", "matrix_by_scalar", "matrix"]
)
def test_array_derivative_instance_is_not_scalar(kind):
    x = symbols("x")
    m = MatrixSymbol("M", 2, 2)
    expression, variable, shape = {
        "scalar": (x**2, x, ()),
        "scalar_by_matrix": (Trace(m), m, (2, 2)),
        "matrix_by_scalar": (x * m, x, (2, 2)),
        "matrix": (m, m, (2, 2, 2, 2)),
    }[kind]
    derivative = ArrayDerivative(expression, variable, evaluate=False)
    assert isinstance(derivative, ArrayDerivative)
    assert derivative.is_scalar is False
    assert derivative.shape == shape
    assert derivative.expr == expression
    assert derivative.variable_count == ((variable, 1),)
    # This is also 1.14's inherited Derivative printer, not a master-only
    # formatting policy: do not print the opaque class name/count tuple.
    assert str(derivative) == f"Derivative({expression}, {variable})"
    assert repr(derivative) == str(derivative)


@pytest.mark.parametrize(
    "matrix_count,scalar_count,expected",
    [
        (2, 1, "Derivative(M, (M, 2), x)"),
        (1, 2, "Derivative(M, M, (x, 2))"),
        (2, 3, "Derivative(M, (M, 2), (x, 3))"),
    ],
)
def test_deferred_array_derivative_uses_inherited_count_printer(
    matrix_count, scalar_count, expected
):
    m = MatrixSymbol("M", 2, 2)
    x = symbols("x")
    derivative = ArrayDerivative(
        m, (m, matrix_count), (x, scalar_count), evaluate=False
    )
    assert str(derivative) == repr(derivative) == expected
    assert derivative.shape == (2, 2) * (matrix_count + 1)
