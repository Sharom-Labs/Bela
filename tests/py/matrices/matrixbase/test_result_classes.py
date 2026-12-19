"""Result classes of matrix operations: the receiver's concrete class
(mutable/immutable, dense/sparse) is kept, against SymPy where it applies."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela

KINDS = [
    "MutableDenseMatrix",
    "MutableSparseMatrix",
    "ImmutableDenseMatrix",
    "ImmutableSparseMatrix",
]


def classof(lib):
    return importlib.import_module(f"{lib.__name__}.matrices.matrixbase").classof


@pytest.mark.parametrize(
    "cls",
    [
        sympy_bela.MutableDenseMatrix,
        sympy_bela.ImmutableDenseMatrix,
        sympy_bela.MutableSparseMatrix,
        sympy_bela.ImmutableSparseMatrix,
    ],
)
def test_complex_parts_and_jordan_class(cls):
    m = cls([[1 + sympy_bela.I, 0], [0, 2]])
    re, im = m.as_real_imag()
    assert type(re) is cls
    assert type(im) is cls
    assert re == cls([[1, 0], [0, 2]])
    assert im == cls([[1, 0], [0, 0]])
    assert type(m.jordan_cell(2, 3)) is cls


@pytest.mark.parametrize("left", KINDS)
@pytest.mark.parametrize("right", KINDS)
def test_classof_concrete_matrix_classes(left, right):
    expected = classof(sympy)(getattr(sympy, left)([[1]]), getattr(sympy, right)([[1]]))
    actual = classof(sympy_bela)(getattr(sympy_bela, left)([[1]]), getattr(sympy_bela, right)([[1]]))
    assert actual is getattr(sympy_bela, expected.__name__)


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
def test_classof_numpy_nominal_fallback(lib):
    numpy = pytest.importorskip("numpy")
    matrix = lib.Matrix([[1]])
    array = numpy.array([[1]])
    assert classof(lib)(array, matrix) is type(matrix)
    assert classof(lib)(matrix, array) is type(matrix)


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
@pytest.mark.parametrize(
    "kind",
    [
        "MutableDenseMatrix",
        "ImmutableDenseMatrix",
        "MutableSparseMatrix",
        "ImmutableSparseMatrix",
    ],
)
@pytest.mark.parametrize(
    ("module", "owner"),
    [
        ("matrixbase", "MatrixBase"),
        ("repmatrix", "MutableRepMatrix"),
        ("repmatrix", "RepMatrix"),
    ],
)
def test_base_copy_preserves_concrete_type_and_data(lib, kind, module, owner):
    original = getattr(lib, kind)([[1, 2], [3, 4]])
    method = getattr(
        importlib.import_module(f"{lib.__name__}.matrices.{module}"), owner
    ).copy
    copied = method(original)
    assert type(copied) is type(original)
    assert copied == original and copied is not original
    if kind.startswith("Mutable"):
        copied[0, 0] = 9
        assert original[0, 0] == 1


@pytest.mark.parametrize("lib", [sympy, sympy_bela])
@pytest.mark.parametrize(
    "kind",
    [
        "MutableDenseMatrix",
        "ImmutableDenseMatrix",
        "MutableSparseMatrix",
        "ImmutableSparseMatrix",
    ],
)
def test_pow_identity_and_concrete_class(lib, kind):
    matrix = getattr(lib, kind)([[1, 1], [0, 1]])
    assert matrix.pow(1) is matrix
    result = matrix.pow(3)
    assert type(result) is type(matrix)
    assert result == getattr(lib, kind)([[1, 3], [0, 1]])
    assert result is not matrix


@pytest.mark.parametrize("same_input", [False, True])
def test_numeric_dense_addition_owns_a_fresh_mutable_result(same_input):
    half = sympy_bela.Rational(1, 2)
    lhs = sympy_bela.Matrix([[1, half], [0, -2]])
    rhs = lhs if same_input else sympy_bela.Matrix([[-1, half], [3, 2]])
    result = lhs.add(rhs)
    expected = [[2, 1], [0, -4]] if same_input else [[0, 1], [3, 0]]
    assert type(result) is sympy_bela.MutableDenseMatrix
    assert result == sympy_bela.Matrix(expected)
    result[0, 1] = 9
    assert lhs[0, 1] == rhs[0, 1] == half
    lhs[0, 0] = 7
    assert result[0, 0] == expected[0][0]
