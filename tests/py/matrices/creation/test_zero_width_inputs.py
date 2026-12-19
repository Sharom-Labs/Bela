"""Empty columns retain their logical row counts during construction."""

import pytest
import sympy_bela.sympy as sympy_bela
from hypothesis import given
from hypothesis import strategies as st


@given(st.lists(st.integers(0, 4), min_size=1, max_size=4))
def test_stacking_zero_width_blocks_preserves_their_heights(heights):
    blocks = [sympy_bela.Matrix(height, 0, []) for height in heights]
    assert sympy_bela.Matrix(blocks).shape == (sum(heights), 0)


def test_mixed_initializer_with_empty_raw_row():
    block = sympy_bela.Matrix(2, 0, [])
    assert sympy_bela.Matrix([block, []]).shape == (2, 0)
    with pytest.raises(ZeroDivisionError, match="division by zero"):
        sympy_bela.Matrix([[1, 2], []])
    assert sympy_bela.Matrix([[], []]).shape == (2, 0)
