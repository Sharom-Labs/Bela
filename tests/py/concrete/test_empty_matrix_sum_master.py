"""#28738: the empty matrix sum has a shaped, typed additive identity."""

import pytest
import sympy_bela.sympy as s
from sympy_bela.sympy.matrices.expressions.special import ZeroMatrix


def test_complete_original_issue_28721():
    matrix = s.MatrixSymbol("M", 3, 3)
    i = s.Symbol("i")
    expression = s.Sum(matrix, (i, 0, -1))
    assert expression.doit() == ZeroMatrix(3, 3)
    assert isinstance(expression.doit(), ZeroMatrix)
    assert expression.simplify() == ZeroMatrix(3, 3)
    assert isinstance(expression.simplify(), ZeroMatrix)


@pytest.mark.parametrize("rows,columns", [(1, 1), (2, 3), (3, 2), (0, 3), (2, 0)])
@pytest.mark.parametrize("lower", [-3, 0, 5])
def test_empty_ranges_preserve_shape_and_matrix_identity(rows, columns, lower):
    i = s.Symbol("i", integer=True)
    matrix = s.MatrixSymbol("M", rows, columns)
    for summand in [matrix, i * matrix, 3 * matrix]:
        expression = s.Sum(summand, (i, lower, lower - 1))
        for actual in [expression.doit(), expression.simplify()]:
            assert isinstance(actual, ZeroMatrix)
            assert actual.shape == (rows, columns)
            assert actual == ZeroMatrix(rows, columns)
            assert actual.as_explicit() == s.zeros(rows, columns)
            assert actual + matrix == matrix


@pytest.mark.parametrize("empty_outer", [False, True])
def test_any_empty_limit_annihilates_the_entire_matrix_sum(empty_outer):
    i, j = s.symbols("i j", integer=True)
    matrix = s.MatrixSymbol("M", 3, 3)
    limits = [(i, 0, 2), (j, 0, -1)] if empty_outer else [(i, 0, -1), (j, 0, 2)]
    expression = s.Sum(matrix, *limits)
    for actual in [expression.doit(), expression.simplify()]:
        assert isinstance(actual, ZeroMatrix)
        assert actual == ZeroMatrix(3, 3)
        assert actual.subs(matrix, s.Identity(3)).as_explicit() == s.zeros(3, 3)


def test_symbolic_bounds_and_dimensions_and_scalar_controls():
    i, lower = s.symbols("i lower", integer=True)
    rows, columns = s.symbols("rows columns", positive=True, integer=True)
    matrix = s.MatrixSymbol("M", rows, columns)
    expression = s.Sum(matrix, (i, lower, lower - 1))
    assert expression.doit() == ZeroMatrix(rows, columns)
    assert expression.simplify() == ZeroMatrix(rows, columns)
    zero = s.Symbol("zero", zero=True)
    assumed_empty = s.Sum(i * matrix, (i, lower, lower + zero - 1))
    assert assumed_empty.doit() == ZeroMatrix(rows, columns)
    assert assumed_empty.simplify() == ZeroMatrix(rows, columns)
    assert s.Sum(i, (i, 0, -1)).doit() is s.S.Zero
    # Karr's reversed nonempty range is not an empty range.
    assert s.Sum(matrix, (i, 0, -2)).doit() == -matrix
