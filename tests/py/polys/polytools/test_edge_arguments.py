"""Poly methods with the zero polynomial, no arguments, or algebraic numbers."""

import pytest
from sympy_bela.sympy import I, Matrix, Poly, sqrt, symbols

x, y = symbols("x y")


def test_coefficients_that_are_algebraic_numbers():
    p = Poly(x - I, x, extension=I)
    assert p.as_list() == [1, -I]
    assert p.retract().as_expr() == x - I


def test_shift_list_takes_one_shift_for_each_generator():
    for shifts in ([], [1], [1, 2, 3]):
        with pytest.raises(ValueError):
            Poly(x * y, x, y).shift_list(shifts)
    assert Poly(x * y, x, y).shift_list([1, 2]) == Poly((x + 1) * (y + 2), x, y)


def test_every_number_is_a_root_of_zero():
    assert Poly(0, x).which_all_roots([0, 1, 1]) == [0, 1]


def test_one_root_in_two_forms_counts_once():
    p = Poly(x**2 - 2 * x - 1, x)
    found = p.which_all_roots([1 + sqrt(2), sqrt(3 + 2 * sqrt(2)), 1 - sqrt(2), 5])
    assert found == [1 + sqrt(2), 1 - sqrt(2)]


def test_irregular_needs_a_matrix_at_the_top():
    with pytest.raises(ValueError):
        Matrix.irregular(0, Matrix([1]))
