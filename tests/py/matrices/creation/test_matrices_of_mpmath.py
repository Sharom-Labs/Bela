"""mpmath's matrices iterate over their entries; they keep their shape here."""

import mpmath
import pytest
import sympy_bela.sympy as sp

WIDE = [[1, 2, 3], [4, 5, 6]]


@pytest.mark.parametrize(
    "cls",
    [
        sp.Matrix,
        sp.ImmutableMatrix,
        sp.SparseMatrix,
        sp.ImmutableSparseMatrix,
        sp.sympify,
    ],
)
def test_shape(cls):
    for rows in (WIDE, [[1, 2, 3]], [[1], [2]], [[7]]):
        assert cls(mpmath.matrix(rows)) == sp.Matrix(rows).evalf()


def test_operators():
    ours, theirs = sp.Matrix(WIDE), mpmath.matrix(WIDE)
    assert ours + theirs == (2 * ours).evalf()
    assert sp.eye(2) * theirs == ours.evalf()


def test_blocks():
    block = mpmath.matrix(WIDE)
    assert sp.Matrix([block, block]) == sp.Matrix(WIDE + WIDE).evalf()


def test_intervals():
    assert sp.Matrix(mpmath.iv.matrix(WIDE)).shape == (2, 3)
