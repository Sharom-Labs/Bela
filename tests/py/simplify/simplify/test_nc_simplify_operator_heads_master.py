"""#28137: an operator's arguments are not the operator itself."""

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.simplify.simplify import nc_simplify


def test_adjoint_word_is_kept():
    a = s.Symbol("a", commutative=False)
    assert nc_simplify(a.adjoint() * a * a.adjoint()) == a.adjoint() * a * a.adjoint()


@pytest.mark.parametrize("exponent", [-3, -2, -1, 1, 2, 3, 4])
@pytest.mark.parametrize("deep", [False, True])
def test_adjacent_words_do_not_erase_operator_heads(exponent, deep):
    a = s.Symbol("a", commutative=False)
    expression = a * a.adjoint() ** exponent * a
    assert nc_simplify(expression, deep=deep) == expression


@pytest.mark.parametrize("diagonal,off_diagonal", [(1, 1), (1, -2), (2, 1), (2, -2)])
def test_nonnormal_matrix_certificates(diagonal, off_diagonal):
    a = s.Symbol("a", commutative=False)
    expression = a * a.adjoint() ** 2 * a
    actual = nc_simplify(expression)
    p, q = diagonal, off_diagonal
    matrix = s.Matrix([[p, q], [0, p]])
    # Independently multiplied integer entries, not simplifier-captured output.
    expected = s.Matrix(
        [
            [p**4 + 2 * p**2 * q**2, 2 * p**3 * q + 2 * p * q**3],
            [2 * p**3 * q, p**4 + 2 * p**2 * q**2],
        ]
    )
    assert expression.subs(a, matrix).doit() == expected
    assert actual.subs(a, matrix).doit() == expected
    assert expected != matrix**4


def test_real_word_optimization_and_original_right_word_form_are_retained():
    a, b = s.symbols("a b", commutative=False)
    assert nc_simplify(a * b * (a * b) ** 2) == (a * b) ** 3
    # Both 1.14 and the full master pin leave the leading-power form alone.
    # This is a compatibility control, not a claim of complete minimization.
    expression = (a * b) ** 2 * a * b
    assert nc_simplify(expression) == expression
