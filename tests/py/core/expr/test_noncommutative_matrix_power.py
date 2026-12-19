"""Matrix powers preserve the order of products of noncommutative entries."""

from sympy_bela.sympy import Matrix, symbols


def test_square_of_matrix_with_noncommutative_entries():
    a, b, c = symbols("A B C", commutative=False)
    matrix = Matrix([[a, b], [c, a]])
    assert matrix**2 == Matrix(
        [[a**2 + b * c, a * b + b * a], [c * a + a * c, c * b + a**2]]
    )
