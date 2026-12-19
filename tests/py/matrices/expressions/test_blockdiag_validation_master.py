"""#28227: reject scalar/array diagonal blocks at the engine boundary."""

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize(
    "value",
    [
        s.Integer(2),
        s.S.Zero,
        s.S.One,
        s.Rational(2, 3),
        s.Symbol("q"),
        s.S.NaN,
        s.Array([[2]]),
    ],
)
def test_nonmatrix_blocks_have_the_exact_master_error(value):
    expected = f"BlockDiagMatrix requires matrix-like objects. Got {type(value).__name__} with value {value}"
    with pytest.raises(ValueError) as caught:
        s.BlockDiagMatrix(value)
    assert str(caught.value) == expected


def test_complete_original_scalar_constructor_case():
    with pytest.raises(
        ValueError, match="BlockDiagMatrix requires matrix-like objects"
    ):
        s.BlockDiagMatrix(2, 2)


@pytest.mark.parametrize("position", [0, 1, 2])
def test_validation_does_not_leave_partial_blocks(position):
    a = s.MatrixSymbol("A", 2, 3)
    b = s.Matrix([[1, 2], [3, 4]])
    blocks = [a, b]
    blocks.insert(position, s.Symbol("invalid"))
    with pytest.raises(ValueError):
        s.BlockDiagMatrix(*blocks)
    assert a.shape == (2, 3)
    assert b == s.Matrix([[1, 2], [3, 4]])
    assert s.BlockDiagMatrix(a, b).shape == (4, 5)


def test_mutable_sparse_symbolic_and_empty_blocks_remain_accepted():
    a = s.Matrix([[1, 2], [3, 4]])
    b = s.SparseMatrix([[5]])
    c = s.MatrixSymbol("C", 0, 3)
    actual = s.BlockDiagMatrix(a, b, c)
    assert actual.shape == (3, 6)
    assert actual.args == (s.ImmutableMatrix(a), s.ImmutableSparseMatrix(b), c)
    assert s.BlockDiagMatrix().shape == (0, 0)
