"""A sum with a multiple of bounds stays one pair of bounds for each number."""

import pytest
import sympy_bela.sympy as s

r = s.Symbol("r", real=True)
unit = s.AccumBounds(0, 1)


@pytest.mark.parametrize(
    ("factor", "low", "high"), [(-1, -1, 1), (-2, -2, 1), (2, 0, 3), (0, 0, 1)]
)
def test_a_number_for_the_factor(factor, low, high):
    assert (unit + r * unit).subs(r, factor) == s.AccumBounds(low, high)


def test_the_ends_of_bounds_are_numbers():
    inner, outer = s.AccumBounds(-1, 0), s.AccumBounds(2, 3)
    assert s.AccumBounds(inner, outer) == s.AccumBounds(-1, 3)
    assert s.AccumBounds(inner, 5) == s.AccumBounds(-1, 5)
