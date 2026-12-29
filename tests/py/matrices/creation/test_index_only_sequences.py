"""Sequences with `__len__` and `__getitem__` but no `__iter__`: Python
iterates over them by index, and so they are rows, columns, index lists and
limits like any list."""

import pytest
import sympy_bela.sympy as sp

x, y = sp.symbols("x y")


class Row:
    def __init__(self, *items):
        self.items = items

    def __len__(self):
        return len(self.items)

    def __getitem__(self, i):
        return self.items[i]


class ConvertibleRow(Row):
    """Its conversion must not decide how it is read as a row."""

    def _sympy_(self):
        return sp.Tuple(*self.items)


rows = pytest.mark.parametrize("R", [Row, ConvertibleRow])
MATRICES = [
    sp.Matrix,
    sp.ImmutableMatrix,
    sp.SparseMatrix,
    sp.ImmutableSparseMatrix,
]


@rows
@pytest.mark.parametrize("M", MATRICES)
def test_matrix(M, R):
    square = M([[1, 2], [3, 4]])
    assert M(R([1, 2], [3, 4])) == square
    assert M(2, 2, R(1, 2, 3, 4)) == square
    assert M(R(1, 2)) == M([1, 2])


@rows
@pytest.mark.parametrize("M", [sp.Matrix, sp.ImmutableMatrix])
def test_rows(M, R):
    square = M([[1, 2], [3, 4]])
    assert M([R(1, 2), R(3, 4)]) == square
    assert M([M([[1, 2]]), R(3, 4)]) == square
    assert M([R(), R()]).shape == (2, 0)
    with pytest.raises(ValueError, match="mismatched dimensions"):
        M([R(1, 2), R(3)])


@pytest.mark.parametrize("M", MATRICES)
def test_no_length_is_an_error(M):
    class NoLength:
        def __getitem__(self, i):
            return (1, 2, 3, 4)[i]

    with pytest.raises(TypeError):
        M(2, 2, NoLength())


@rows
@pytest.mark.parametrize(
    "A", [sp.Array, sp.MutableDenseNDimArray, sp.ImmutableSparseNDimArray]
)
def test_array(A, R):
    square = A([[1, 2], [3, 4]])
    assert A([R(1, 2), R(3, 4)]) == square
    assert A(R(1, 2, 3, 4), (2, 2)) == square


@rows
def test_matrix_arguments(R):
    m = sp.Matrix([[1, 2], [3, 4]])
    assert m[R(0, 1), R(0)] == sp.Matrix([1, 3])
    assert m.extract(R(1), R(0, 1)) == sp.Matrix([[3, 4]])
    assert sp.Matrix([1, 2]).dot(R(3, 4)) == 11
    assert sp.Matrix([x * y]).jacobian(R(x, y)) == sp.Matrix([[y, x]])
    block = sp.eye(1)
    assert sp.BlockMatrix(R(R(block, block), R(block, block))).shape == (2, 2)


@rows
def test_other_arguments(R):
    assert sp.integrate(x, R(x, 0, 1)) == sp.Rational(1, 2)
    assert sp.Sum(x, R(x, 0, 3)).doit() == 6
    assert sp.Point(R(1, 2)) == sp.Point(1, 2)
    assert sp.Poly(x + y, R(x, y)).gens == (x, y)


def test_objects_that_do_not_iterate_stay_elements():
    a = sp.MatrixSymbol("A", 2, 2)
    b = sp.IndexedBase("b")
    assert sp.Matrix([b[0], b[1]]).shape == (2, 1)
    assert sp.Matrix([[a[0, 0], a[0, 1]]]).shape == (1, 2)
    assert sp.Matrix(["x", "y"]) == sp.Matrix([x, y])
