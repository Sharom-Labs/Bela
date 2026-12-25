"""Substitution in an expression replaces entries of its matrices, never their
dimensions or the positions of a sparse one."""

import pytest
from sympy_bela.sympy import (
    Function,
    ImmutableMatrix,
    ImmutableSparseMatrix,
    Integer,
    Matrix,
    Tuple,
    symbols,
)

x = symbols("x")
f = Function("f")
DENSE = ImmutableMatrix([[1, 2], [2, 4]])
SPARSE = ImmutableSparseMatrix(2, 2, {(0, 1): 1, (1, 1): x})

SUBSTITUTIONS = {
    "subs": lambda e, a, b: e.subs(a, b),
    "xreplace": lambda e, a, b: e.xreplace({Integer(a): b}),
    "replace": lambda e, a, b: e.replace(Integer(a), b),
}


@pytest.mark.parametrize("name", SUBSTITUTIONS)
@pytest.mark.parametrize("matrix", [DENSE, SPARSE])
@pytest.mark.parametrize("old", [0, 1, 2, 4])
@pytest.mark.parametrize("new", [Integer(3), x])
def test_only_entries_are_replaced(name, matrix, old, new):
    substitute = SUBSTITUTIONS[name]
    entries = [new if e == old else e for e in matrix]
    expected = type(matrix)(*matrix.shape, entries)
    assert substitute(f(matrix), old, new) == f(expected)
    assert substitute(Tuple(matrix, old), old, new) == Tuple(expected, new)


def test_whether_a_constant_matrix_is_hypergeometric():
    # An error or an answer, but no crash.
    try:
        DENSE.is_hypergeometric(2)
    except ValueError:
        pass


def test_a_diagonal_system_is_square():
    assert Matrix([[2, 0], [0, 4]]).diagonal_solve(Matrix([2, 2])) == Matrix([1, Integer(1) / 2])
    for matrix in (Matrix(3, 0, []), Matrix([[2, 0]]), Matrix([[2], [0]])):
        with pytest.raises(TypeError):
            matrix.diagonal_solve(Matrix([1] * matrix.rows))
