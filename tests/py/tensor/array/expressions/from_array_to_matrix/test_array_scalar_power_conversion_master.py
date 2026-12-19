"""Master #30132: scalar powers are not arbitrary tensor repetitions."""

import pytest
from sympy_bela.sympy import Identity, Lambda, MatrixSymbol, Rational, Trace, log, symbols
from sympy_bela.sympy.tensor.array.expressions.array_expressions import (
    ArrayElementwiseApplyFunc,
    ArraySymbol,
)
from sympy_bela.sympy.tensor.array.expressions.from_array_to_matrix import (
    convert_array_to_matrix,
)
from sympy_bela.sympy.tensor.array.expressions.from_matrix_to_array import (
    convert_matrix_to_array,
)


@pytest.mark.parametrize("kind", ["integer", "positive_symbol", "fraction", "negative"])
def test_plain_scalar_power_remains_scalar(kind):
    x = symbols("x")
    t = symbols("t", positive=True)
    exponent = {
        "integer": 2,
        "positive_symbol": t,
        "fraction": Rational(1, 2),
        "negative": -1,
    }[kind]
    expression = x**exponent
    assert convert_matrix_to_array(expression) == expression


@pytest.mark.parametrize("kind", ["positive_symbol", "fraction", "negative"])
def test_trace_power_conversion_and_public_gradient(kind):
    m = MatrixSymbol("M", 2, 2)
    t = symbols("t", positive=True)
    exponent = {"positive_symbol": t, "fraction": Rational(1, 2), "negative": -1}[kind]
    expression = Trace(m) ** exponent
    converted = convert_matrix_to_array(expression)
    assert isinstance(converted, ArrayElementwiseApplyFunc)
    assert converted.shape == ()
    assert convert_array_to_matrix(converted) == expression
    assert converted.as_explicit() == (m[0, 0] + m[1, 1]) ** exponent
    coefficient = (
        t * Trace(m) ** t / Trace(m)
        if kind == "positive_symbol"
        else exponent * Trace(m) ** (exponent - 1)
    )
    assert expression.diff(m) == coefficient * Identity(2)
    explicit = expression.diff(m).as_explicit()
    for i in range(2):
        for j in range(2):
            assert (explicit[i, j] - expression.diff(m[i, j])).expand() == 0


def test_positive_integer_trace_power_keeps_tensor_representation():
    m = MatrixSymbol("M", 2, 2)
    trace = convert_matrix_to_array(Trace(m))
    from sympy_bela.sympy.tensor.array.expressions.array_expressions import (
        _array_tensor_product,
    )

    assert convert_matrix_to_array(Trace(m) ** 2) == _array_tensor_product(trace, trace)


def test_rank_zero_array_function_explicit_unwraps_scalar():
    a = ArraySymbol("A", ())
    t = symbols("t")
    expression = ArrayElementwiseApplyFunc(Lambda(t, t + 1), a)
    assert expression.as_explicit() == a[()] + 1


def test_matrix_dependent_exponent_is_not_captured_in_conversion_lambda():
    # Rejected master error: the lambda hides a matrix-dependent exponent
    # from the array-derivative chain rule. Keep this scalar power explicit.
    m = MatrixSymbol("M", 2, 2)
    expression = Trace(m) ** m[0, 1]
    assert convert_matrix_to_array(expression) == expression
    assert expression.diff(m)[0, 1] == expression * log(Trace(m))
