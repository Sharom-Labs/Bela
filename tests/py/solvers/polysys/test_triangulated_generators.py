"""solve_triangulated without given generators."""

import pytest
from sympy_bela.sympy import solve_triangulated, symbols

x, y = symbols("x y")


def test_generators_are_found():
    assert solve_triangulated([x]) == [(0,)]
    assert solve_triangulated([x**2 - 1, y - x]) == [(-1, -1), (1, 1)]


def test_no_equation_left():
    with pytest.raises(IndexError):
        solve_triangulated([0], x)
