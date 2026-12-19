"""Reviewed #25150/#30132 public scalar matrix derivatives."""

import pytest
from sympy_bela.sympy import (
    Derivative,
    MatPow,
    Matrix,
    MatrixSymbol,
    OneMatrix,
    Symbol,
    Trace,
    ZeroMatrix,
    diff,
    symbols,
)
from sympy_bela.sympy.matrices.expressions.matexpr import MatrixExpr
from sympy_bela.sympy.tensor.array.array_derivatives import ArrayDerivative


def test_scalar_factor_inside_matrix_power():
    x = Symbol("x")
    f = MatrixSymbol("F", 3, 3)
    assert ((x * f) ** 2).diff(x) == 2 * x * f**2


@pytest.mark.parametrize("exponent", [1, 2, 3])
def test_explicit_positive_matrix_power(exponent):
    m, n = symbols("m n")
    base = Matrix([[0, m], [n, 0]])
    expression = MatPow(base, exponent)
    expected = (base**exponent).diff(m)
    assert expression.diff(m) == expected
    assert expression._eval_derivative(m) == expected


def test_explicit_zero_power_derivative():
    m = Symbol("m")
    assert MatPow(Matrix([[m, 0], [0, m]]), 0).diff(m) == ZeroMatrix(2, 2)


@pytest.mark.parametrize("exponent", [-1, -2, Symbol("i")])
def test_unsupported_power_keeps_array_derivative(exponent):
    m, n = symbols("m n")
    expression = MatPow(Matrix([[0, m], [n, 0]]), exponent)
    result = expression.diff(m)
    assert type(result) is ArrayDerivative
    assert result == ArrayDerivative(expression, m, evaluate=False)
    assert result.shape == (2, 2)
    assert result.doit(deep=False) == result
    # Default doit evaluates the matrix power first, unlike construction.
    assert result.doit() == expression.doit().diff(m)


def test_trace_of_symbolic_quadratic_by_scalar():
    n = Symbol("N")
    x = MatrixSymbol("x", n, 1)
    one = OneMatrix(n, 1)
    m = Symbol("m")
    d = x - m * one
    expected = -Trace((-m * one.T + x.T) * one) - Trace(one.T * (-m * one + x))
    assert diff(Trace(d.T * d), m) == expected


def test_custom_matrix_expression_derivative_stays_unevaluated():
    class CustomMatExpr(MatrixExpr):
        shape = (2, 2)

        def __new__(cls, arg):
            return super().__new__(cls, arg)

    t = Symbol("t")
    expression = CustomMatExpr(t)
    assert expression._eval_derivative(t) is None
    assert Derivative(expression, t).doit() == Derivative(expression, t)
    result = expression.diff(t)
    assert type(result) is ArrayDerivative
    assert result.shape == (2, 2)
    assert result.doit() == result
    s = Symbol("s")
    assert expression.diff(s) == ZeroMatrix(2, 2)
    assert type(Derivative(expression, s)) is ArrayDerivative
    assert Derivative(expression, s, evaluate=True) == ZeroMatrix(2, 2)
    assert Derivative(expression, s).doit() == ZeroMatrix(2, 2)


def test_custom_matrix_derivative_override_is_respected():
    from sympy_bela.sympy import Identity

    class CustomMatrix(MatrixExpr):
        shape = (2, 2)

        def _eval_derivative(self, x):
            return Identity(2)

    t = Symbol("t")
    assert CustomMatrix(t).diff(t) == Identity(2)


@pytest.mark.parametrize("sparse", [False, True])
def test_mixed_explicit_symbolic_gradient_entries(sparse):
    from sympy_bela.sympy import SparseMatrix

    x = MatrixSymbol("X", 2, 2)
    literal = x.as_explicit()
    if sparse:
        literal = SparseMatrix(literal)
    expression = literal * x
    result = expression.diff(x)
    assert result.shape == (2, 2, 2, 2)
    entries = result.as_explicit()
    explicit = expression.as_explicit()
    for a in range(2):
        for b in range(2):
            for i in range(2):
                for j in range(2):
                    assert entries[a, b, i, j] == explicit[i, j].diff(x[a, b])


def test_independent_matrix_derivatives_keep_shaped_zero():
    t = Symbol("t")
    f = MatrixSymbol("F", 2, 2)
    g = MatrixSymbol("G", 2, 2)
    assert (f + g).diff(t) == ZeroMatrix(2, 2)
    assert MatPow(f, 10**30).diff(t) == ZeroMatrix(2, 2)
    assert MatPow(f, -1).diff(t) == ZeroMatrix(2, 2)
    with pytest.raises(ValueError, match="Can't calculate derivative wrt"):
        f.diff(t**2)


def test_deep_array_derivative_keeps_sparse_matrix_family():
    from sympy_bela.sympy import ImmutableSparseMatrix

    t = Symbol("t")
    matrix = ImmutableSparseMatrix([[t**2, 0], [0, 0]])
    derivative = ArrayDerivative(matrix, t, evaluate=False)
    result = derivative.doit()
    assert type(result) is ImmutableSparseMatrix
    assert result == ImmutableSparseMatrix([[2 * t, 0], [0, 0]])
