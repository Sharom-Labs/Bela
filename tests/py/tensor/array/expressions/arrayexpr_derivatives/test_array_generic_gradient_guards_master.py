"""Master #25150/#30132: unsupported dependence must not become zero."""

from itertools import product

import pytest
from sympy_bela.sympy import Identity, Integer, MatrixSymbol, sin, symbols
from sympy_bela.sympy.tensor.array.expressions.array_expressions import (
    ArraySymbol,
    OneArray,
    ZeroArray,
    get_shape,
)
from sympy_bela.sympy.tensor.array.expressions.arrayexpr_derivatives import array_derive
from sympy_bela.sympy.tensor.functions import TensorProduct


def dependent_cases():
    a = ArraySymbol("A", (2, 3))
    i = symbols("i", integer=True)
    n = symbols("n", integer=True, positive=True)
    m = MatrixSymbol("M", 2, 2)
    p = MatrixSymbol("P", 2, 2)
    return {
        "entry": (a[0, 1], a),
        "entry_index": (a[i, 1], i),
        "entry_self": (a[0, 1], a[0, 1]),
        "tensor": (TensorProduct(m, p), m),
        "one_dimension": (OneArray(n, 2), n),
    }


@pytest.mark.parametrize("kind", list(dependent_cases()))
def test_dependent_generic_array_gradient_is_not_false_zero(kind):
    expression, variable = dependent_cases()[kind]
    with pytest.raises(
        NotImplementedError, match="^algorithm not implemented for this case$"
    ):
        array_derive(expression, variable)


@pytest.mark.parametrize("kind", ["entry", "tensor", "one"])
def test_independent_generic_array_gradient_retains_output_axes(kind):
    a = ArraySymbol("A", (2, 3))
    b = ArraySymbol("B", (2, 3))
    m = MatrixSymbol("M", 2, 2)
    p = MatrixSymbol("P", 2, 2)
    expression = {
        "entry": a[0, 1],
        "tensor": TensorProduct(m, p),
        "one": OneArray(2, 3),
    }[kind]
    actual = array_derive(expression, b)
    # Master's generic Expr fallback loses the output axes for OneArray
    # and TensorProduct. Reject that wrong-shape zero, retaining exact
    # master behavior for the scalar ArrayElement case.
    shape = b.shape + get_shape(expression)
    assert actual == ZeroArray(*shape)
    assert actual.shape == shape
    explicit = actual.as_explicit()
    for indices in product(*(range(int(d)) for d in shape)):
        assert explicit[indices] == 0


@pytest.mark.parametrize(
    "kind",
    [
        "number",
        "function",
        "entry",
        "array",
        "matrix",
        "zero",
        "one",
        "tensor",
        "identity",
    ],
)
def test_independent_scalar_variable_keeps_output_shape(kind):
    x, y = symbols("x y")
    a = ArraySymbol("A", (2, 3))
    m = MatrixSymbol("M", 2, 2)
    p = MatrixSymbol("P", 2, 2)
    expression = {
        "number": Integer(7),
        "function": sin(y),
        "entry": a[0, 1],
        "array": a,
        "matrix": m,
        "zero": ZeroArray(2, 3),
        "one": OneArray(2, 3),
        "tensor": TensorProduct(m, p),
        "identity": Identity(2),
    }[kind]
    shape = get_shape(expression)
    actual = array_derive(expression, x)
    assert actual == ZeroArray(*shape)
    assert get_shape(actual) == shape
    if shape:
        explicit = actual.as_explicit()
        for indices in product(*(range(int(d)) for d in shape)):
            assert explicit[indices] == 0
