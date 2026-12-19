"""Master #25150/#30132: embed matrix/vector gradients on a diagonal."""

from itertools import product

import pytest
from sympy_bela.sympy import Identity, MatrixSymbol
from sympy_bela.sympy.matrices.expressions.diagonal import DiagMatrix, DiagonalMatrix
from sympy_bela.sympy.matrices.expressions.special import MatrixUnit
from sympy_bela.sympy.tensor.array.expressions.array_expressions import (
    ArraySymbol,
    Reshape,
    ZeroArray,
    _array_diagonal,
    _array_tensor_product,
)
from sympy_bela.sympy.tensor.array.expressions.arrayexpr_derivatives import array_derive


def diagonal_cases():
    v = MatrixSymbol("V", 2, 1)
    w = MatrixSymbol("W", 1, 2)
    o = MatrixSymbol("O", 1, 1)
    m = MatrixSymbol("M", 2, 2)
    return {
        "column": (DiagMatrix(v), v),
        "row": (DiagMatrix(w), w),
        "one": (DiagMatrix(o), o),
        "scaled": (DiagMatrix(2 * v), v),
        "transpose": (DiagMatrix(v.T), v),
        "square": (DiagonalMatrix(m), m),
        "scaled_square": (DiagonalMatrix(2 * m), m),
        "independent_column": (DiagMatrix(v), MatrixSymbol("X", 2, 3)),
        "independent_square": (DiagonalMatrix(m), ArraySymbol("X", (2, 2, 2))),
    }


@pytest.mark.parametrize("kind", list(diagonal_cases()))
def test_diagonal_array_gradient(kind):
    expression, variable = diagonal_cases()[kind]
    rank = len(variable.shape)
    if kind.startswith("independent"):
        expected = ZeroArray(*(variable.shape + expression.shape))
    else:
        darg = array_derive(expression.args[0], variable)
        identity = Identity(expression.shape[0])
        tensor = _array_tensor_product(darg, identity)
        if isinstance(expression, DiagMatrix):
            axis = rank if expression.args[0].shape[0] != 1 else rank + 1
            expected = Reshape(
                _array_diagonal(tensor, (axis, rank + 2)),
                variable.shape + expression.shape,
            )
        else:
            expected = _array_diagonal(tensor, (rank, rank + 1, rank + 2))
    actual = array_derive(expression, variable)
    assert actual == expected
    assert actual.shape == variable.shape + expression.shape
    explicit = actual.as_explicit()
    original = expression.as_explicit()
    for indices in product(*(range(int(d)) for d in actual.shape)):
        if kind.startswith("independent"):
            value = 0
        else:
            value = original[indices[rank:]].diff(variable[indices[:rank]])
        assert explicit[indices] == value


@pytest.mark.parametrize("shape", [(2, 3), (3, 2)])
def test_rectangular_diagonal_matrix_gradient_rejected(shape):
    m = MatrixSymbol("M", *shape)
    with pytest.raises(
        NotImplementedError, match="^derivative of a non-square DiagonalMatrix$"
    ):
        array_derive(DiagonalMatrix(m), m)


@pytest.mark.parametrize("kind", ["column", "row", "square", "off_diagonal"])
def test_scalar_entry_variable_keeps_its_nonzero_matrix_gradient(kind):
    # Rejected master error: MatrixSymbol's unequal-variable dispatch
    # assumes x.shape, raising AttributeError for its own scalar entry.
    # The correct parent gradient is a matrix unit, not an independent zero.
    variable = {
        "column": MatrixSymbol("V", 2, 1),
        "row": MatrixSymbol("W", 1, 2),
        "square": MatrixSymbol("M", 2, 2),
        "off_diagonal": MatrixSymbol("M", 2, 2),
    }[kind]
    i, j = {"column": (1, 0), "row": (0, 1), "square": (0, 0), "off_diagonal": (0, 1)}[
        kind
    ]
    entry = variable[i, j]
    assert array_derive(variable, entry) == MatrixUnit(*variable.shape, i, j)
    expression = (
        DiagMatrix(variable) if kind in ("column", "row") else DiagonalMatrix(variable)
    )
    actual = array_derive(expression, entry)
    assert actual.shape == expression.shape
    explicit = actual.as_explicit()
    original = expression.as_explicit()
    for r in range(2):
        for c in range(2):
            assert explicit[r, c] == original[r, c].diff(entry)
