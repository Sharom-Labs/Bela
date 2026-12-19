"""Extreme offsets must raise SymPy's errors, never panic or wrap.

The master empty-offset API is explicitly deferred in matrix-master-adoptions.md.
Only an empty main diagonal is adopted; other empty diagonals still raise.
"""

import pytest
import sympy_bela.sympy as s


@pytest.mark.parametrize(
    "matrix_type",
    [
        s.MutableDenseMatrix,
        s.ImmutableDenseMatrix,
        s.MutableSparseMatrix,
        s.ImmutableSparseMatrix,
    ],
)
@pytest.mark.parametrize(
    "rows,cols", [(0, 0), (0, 3), (3, 0), (1, 1), (2, 3), (3, 2), (3, 3)]
)
@pytest.mark.parametrize(
    "offset", [-(2**63), -(2**63) + 1, -4, -3, -2, -1, 0, 1, 2, 3, 4, 2**63 - 1]
)
def test_diagonal_integer_limits_follow_sympy(matrix_type, rows, cols, offset):
    matrix = matrix_type(rows, cols, lambda i, j: 10 * i + j)
    expected = [
        matrix[i, j] for i in range(rows) for j in range(cols) if j - i == offset
    ]
    if not expected and not (offset == 0 and (rows == 0 or cols == 0)):
        # SymPy's loop reads `self[r, c]` before it can stop at the edge, so
        # an offset past the edge is an IndexError from the indexing (as
        # SymPy 1.14 raises); one at the edge is the ValueError.
        r = 0 if offset > 0 else -offset
        c = 0 if r else offset
        if r == rows or c == cols:
            with pytest.raises(
                ValueError, match=f"The {offset} diagonal is out of range"
            ):
                matrix.diagonal(offset)
        else:
            past = r if r > rows else c
            with pytest.raises(IndexError, match=rf"Index out of range: a\[{past}\]"):
                matrix.diagonal(offset)
        return
    result = matrix.diagonal(offset)
    assert type(result) is type(matrix)
    assert result.shape == (1, len(expected))
    assert list(result) == expected


@pytest.mark.parametrize("invalid", [s.pi, s.Rational(1, 2), 1.0, s.Symbol("k")])
def test_noninteger_offset_validation_is_preserved(invalid):
    with pytest.raises(ValueError):
        s.eye(3).diagonal(invalid)
