"""Master #25150: a matrix-entry derivative is not the zero matrix."""

import pytest
from sympy_bela.sympy import (
    Derivative,
    ImmutableMatrix,
    KroneckerDelta,
    MatrixSymbol,
    ZeroMatrix,
    conjugate,
    symbols,
    trace,
)
from sympy_bela.sympy.matrices.exceptions import NonInvertibleMatrixError
from sympy_bela.sympy.matrices.expressions.special import MatrixUnit


@pytest.mark.parametrize("rows,cols,i,j", [(2, 3, 0, 1), (3, 2, 2, 0), (1, 1, 0, 0)])
def test_matrix_entry_derivatives(rows, cols, i, j):
    # Explicit master value; SymPy 1.14 incorrectly gives ZeroMatrix.
    x = MatrixSymbol("X", rows, cols)
    unit = MatrixUnit(rows, cols, i, j)
    expected = ImmutableMatrix(rows, cols, lambda r, c: int((r, c) == (i, j)))
    assert x.diff(x[i, j]) == unit
    assert x[i, j].diff(x) == unit
    assert Derivative(x, x[i, j]).doit() == unit
    assert Derivative(x[i, j], x).doit() == unit
    assert unit.shape == (rows, cols)
    assert unit.as_explicit() == expected
    assert unit.func(*unit.args) == unit


def test_direct_matrix_derivative_constructor_is_array_aware():
    from sympy_bela.sympy.tensor.array.array_derivatives import ArrayDerivative

    x = MatrixSymbol("X", 2, 3)
    derivative = Derivative(x, x)
    assert isinstance(derivative, ArrayDerivative)
    assert derivative.shape == (2, 3, 2, 3)
    assert derivative.doit() == x.diff(x)
    assert Derivative(x, x, evaluate=True) == x.diff(x)
    explicit = derivative.doit().as_explicit()
    for r in range(2):
        for c in range(3):
            for i in range(2):
                for j in range(3):
                    assert explicit[r, c, i, j] == int((r, c) == (i, j))


def test_unit_symbolic_entries_and_substitution():
    m, n = symbols("m n", integer=True, positive=True)
    i, j, r, c = symbols("i j r c", integer=True)
    x = MatrixSymbol("X", m, n)
    unit = MatrixUnit(m, n, i, j)
    assert x.diff(x[i, j]) == unit
    assert x[i, j].diff(x) == unit
    assert unit[r, c] == (
        KroneckerDelta(i, r, (0, m - 1)) * KroneckerDelta(j, c, (0, n - 1))
    )
    assert unit.subs({m: 2, n: 3, i: 1, j: 2}).as_explicit() == ImmutableMatrix(
        [[0, 0, 0], [0, 0, 1]]
    )


def test_unit_transpose_adjoint_and_real_imag():
    unit = MatrixUnit(2, 3, 0, 1)
    transposed = MatrixUnit(3, 2, 1, 0)
    assert unit.T == transposed
    assert unit.adjoint() == transposed
    assert conjugate(unit) == unit
    assert unit.as_real_imag() == (unit, ZeroMatrix(2, 3))
    assert unit.T.as_explicit() == unit.as_explicit().T


def test_independent_matrix_entry_derivatives_remain_zero():
    x, y = MatrixSymbol("X", 2, 3), MatrixSymbol("Y", 2, 3)
    assert x.diff(y[0, 1]) == ZeroMatrix(2, 3)
    assert x[0, 1].diff(y) == ZeroMatrix(2, 3)
    assert x.diff(symbols("t")) == ZeroMatrix(2, 3)
    assert x[0, 1].diff(x[0, 1]) == 1
    assert x[0, 1].diff(x[1, 0]) == 0


def test_unit_trace_rejects_master_diagonal_regression():
    # Master incorrectly returns zero on diagonal units of size > 1.
    # Check actual entries, not the erroneous upstream trace hook.
    for n in (1, 2, 3):
        for i in range(n):
            for j in range(n):
                unit = MatrixUnit(n, n, i, j)
                assert trace(unit) == int(i == j) == unit.as_explicit().trace()


def test_transposed_matrix_entry_derivative_keeps_shape():
    # Master inherits a missing transpose in the scalar derivative hook.
    x = MatrixSymbol("X", 2, 3)
    result = x.T.diff(x[0, 1])
    assert result == MatrixUnit(3, 2, 1, 0)
    assert result.shape == x.T.shape
    assert result.as_explicit() == x.T.as_explicit().diff(x[0, 1])


def test_unit_inverse():
    unit = MatrixUnit(1, 1, 0, 0)
    assert unit.inverse() == unit
    with pytest.raises(NonInvertibleMatrixError, match="Cannot invert this MatrixUnit"):
        MatrixUnit(2, 2, 0, 1).inverse()
