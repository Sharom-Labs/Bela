"""Matrix permutations check ordered bounds before converting indices."""

import pytest
from sympy_bela.sympy import Matrix, Symbol, oo, zoo


@pytest.mark.parametrize(
    ("method", "indices", "error"),
    [
        ("permute_cols", [0, oo], IndexError),
        ("permute_cols", [[0, -oo]], IndexError),
        ("permute_rows", [Symbol("x"), 2], TypeError),
        ("permute_rows", [[0, 1], [zoo, 2]], TypeError),
    ],
)
def test_permutation_index_comparison(method, indices, error):
    matrix = Matrix([[1, 2, 3], [4, 5, 6], [7, 8, 9]])
    with pytest.raises(error):
        getattr(matrix, method)(indices)


def test_permute_valid_rows_and_columns():
    matrix = Matrix([[1, 2, 3], [4, 5, 6]])
    assert matrix.permute_rows([1, 0]) == Matrix([[4, 5, 6], [1, 2, 3]])
    assert matrix.permute_cols([[0, 2]]) == Matrix([[3, 2, 1], [6, 5, 4]])
