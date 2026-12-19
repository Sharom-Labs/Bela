"""Continuous fuzz seed 21, case 95: storage must not hide zero entries."""

import pytest
import sympy_bela.sympy as sr
from hypothesis import given
from hypothesis import strategies as st


def test_archived_matrix_has_zero():
    x, y = sr.symbols("x y")
    assert sr.Matrix([[x, 0], [1, y]]).has(0)


@pytest.mark.parametrize(
    "ctor", [sr.Matrix, sr.ImmutableMatrix, sr.SparseMatrix, sr.ImmutableSparseMatrix]
)
@given(st.lists(st.integers(-3, 3), max_size=9))
def test_has_agrees_with_searching_the_cells(ctor, integers):
    entries = [sr.Integer(n) for n in integers]
    matrix = ctor(len(entries), 1, entries)
    for pattern in (sr.S.Zero, type(sr.S.Zero), sr.Integer):
        assert matrix.has(pattern) == any(cell.has(pattern) for cell in entries)


def test_float_zero_keeps_scalar_matching_semantics():
    cell = sr.Float(0)
    assert sr.Matrix([[cell]]).has(sr.S.Zero) == cell.has(sr.S.Zero)
