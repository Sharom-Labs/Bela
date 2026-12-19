"""Master #25150: powers use matrix-aware base and exponent gradients."""

import pytest
from sympy_bela.sympy import Identity, MatrixSymbol, Trace, cos, log, sin, symbols
from sympy_bela.sympy.matrices.expressions.special import MatrixUnit
from sympy_bela.sympy.tensor.array.expressions.arrayexpr_derivatives import array_derive


@pytest.mark.parametrize(
    "kind", ["square", "symbolic", "exponent", "both", "sum", "function"]
)
def test_scalar_power_matrix_gradients(kind):
    m = MatrixSymbol("M", 2, 2)
    t = symbols("t", positive=True)
    trace = Trace(m)
    identity = Identity(2)
    unit = MatrixUnit(2, 2, 0, 1)
    cases = {
        "square": (trace**2, 2 * trace * identity),
        "symbolic": (trace**t, (t * trace**t / trace) * identity),
        "exponent": (t**trace, log(t) * t**trace * identity),
        "both": (
            trace ** m[0, 1],
            trace ** m[0, 1] * (log(trace) * unit + m[0, 1] / trace * identity),
        ),
        "sum": ((trace + 1) ** 2, (2 * trace + 2) * identity),
        "function": (sin(trace) ** 2, 2 * sin(trace) * cos(trace) * identity),
    }
    expression, expected = cases[kind]
    assert array_derive(expression, m) == expected
    # Check the actual finite-matrix gradient independently, including the
    # derivative of a variable exponent at the off-diagonal coordinate.
    explicit = array_derive(expression, m).as_explicit()
    for i in range(2):
        for j in range(2):
            assert (explicit[i, j] - expression.diff(m[i, j])).expand() == 0


def test_public_variable_exponent_does_not_copy_master_missing_term():
    # Master's public conversion captures the exponent in a Lambda and
    # drops its derivative. Native preserves both base and exponent terms.
    m = MatrixSymbol("M", 2, 2)
    expression = Trace(m) ** m[0, 1]
    gradient = expression.diff(m)
    assert gradient == array_derive(expression, m)
    assert gradient[0, 1] == expression * log(Trace(m))
    for i in range(2):
        for j in range(2):
            assert (gradient[i, j] - expression.diff(m[i, j])).expand() == 0
