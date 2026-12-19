"""Master #25150: dependent scalar array gradients must not become zero."""

import pytest
from sympy_bela.sympy import (
    Function,
    Identity,
    ImmutableMatrix,
    Integral,
    MatrixSymbol,
    Trace,
    atan2,
    cos,
    det,
    exp,
    sin,
    symbols,
)
from sympy_bela.sympy.tensor.array.expressions.array_expressions import ZeroArray
from sympy_bela.sympy.tensor.array.expressions.arrayexpr_derivatives import array_derive


def assert_entries(gradient, expected):
    assert gradient.shape == (2, 2)
    explicit = gradient.as_explicit()
    for i in range(2):
        for j in range(2):
            assert explicit[i, j] == expected[i][j]


def test_scalar_sum_and_product_gradients():
    m = MatrixSymbol("M", 2, 2)
    t = symbols("t")
    assert array_derive(t + 1, m) == ZeroArray(2, 2)
    assert_entries(array_derive(m[0, 0] + 2 * m[1, 0], m), [[1, 0], [2, 0]])
    assert_entries(array_derive(m[0, 0] * m[1, 0], m), [[m[1, 0], 0], [m[0, 0], 0]])


def test_scalar_power_gradients():
    m = MatrixSymbol("M", 2, 2)
    assert_entries(array_derive(m[0, 0] ** 3, m), [[3 * m[0, 0] ** 2, 0], [0, 0]])


def test_trace_gradient_and_scalar_sum():
    m = MatrixSymbol("M", 2, 2)
    t = symbols("t")
    assert_entries(array_derive(Trace(m), m), [[1, 0], [0, 1]])
    assert (Trace(m) + t).diff(m) == Identity(2)


def test_scalar_function_chain_rule():
    m = MatrixSymbol("M", 2, 2)
    expression = sin(Trace(m)) + exp(m[0, 1])
    assert_entries(
        array_derive(expression, m),
        [[cos(Trace(m)), exp(m[0, 1])], [0, cos(Trace(m))]],
    )
    assert expression.diff(m) == cos(Trace(m)) * Identity(2) + exp(m[0, 1]) * (
        m[0, 1].diff(m)
    )


def test_multi_argument_scalar_function_chain_rule():
    m = MatrixSymbol("M", 2, 2)
    denominator = Trace(m) ** 2 + m[0, 1] ** 2
    assert_entries(
        array_derive(atan2(Trace(m), m[0, 1]), m),
        [
            [m[0, 1] / denominator, -Trace(m) / denominator],
            [0, m[0, 1] / denominator],
        ],
    )


def test_determinant_gradient():
    m = MatrixSymbol("M", 2, 2)
    gradient = array_derive(det(m), m)
    assert_entries(gradient, (det(m) * m.I.T).as_explicit().tolist())
    numeric = gradient.subs(m, ImmutableMatrix([[1, 2], [3, 5]])).as_explicit().doit()
    assert numeric.tolist() == [[5, -3], [-2, 1]]
    assert det(m).diff(m) == det(m) * m.I.T


def test_dependent_unsupported_scalar_is_not_zero():
    m = MatrixSymbol("M", 2, 2)
    t = symbols("t")
    with pytest.raises(
        NotImplementedError, match="^algorithm not implemented for this case$"
    ):
        array_derive(Integral(m[0, 0], t), m)


def test_function_of_non_scalar_argument_is_rejected():
    m = MatrixSymbol("M", 2, 2)
    f = Function("f")
    with pytest.raises(
        NotImplementedError,
        match="^derivative of a function of a non-scalar argument is not supported$",
    ):
        array_derive(f(m), m)
