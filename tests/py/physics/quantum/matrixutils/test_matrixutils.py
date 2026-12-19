"""matrixutils helpers (flatten_scalar, matrix_dagger) on SymPy, numpy and
scipy.sparse inputs, against SymPy (no upstream tests cover them)."""

import importlib

import pytest
from compat_imports import import_compat


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_flatten_scalar_explicit_and_scalar_domains(lib):
    root = import_compat(lib)
    flatten = importlib.import_module(
        f"{lib}.physics.quantum.matrixutils"
    ).flatten_scalar
    for cls in (root.Matrix, root.ImmutableMatrix, root.SparseMatrix):
        for scalar in (root.Symbol("x"), root.I, root.Integer(3)):
            assert flatten(cls([[scalar]])) == scalar
        larger = cls([[1, 2]])
        assert flatten(larger) is larger
        empty = cls([])
        assert flatten(empty) is empty
    for value in (None, 3, "raw", [1, 2], object(), 2j):
        assert flatten(value) is value


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_flatten_scalar_numpy_and_sparse_domains(lib):
    np = pytest.importorskip("numpy")
    sparse = pytest.importorskip("scipy.sparse")
    flatten = importlib.import_module(
        f"{lib}.physics.quantum.matrixutils"
    ).flatten_scalar
    for make in (np.array, sparse.csr_matrix):
        value = make([[2 + 3j]])
        result = flatten(value)
        assert type(result) is complex
        assert result == 2 + 3j
        larger = make([[1, 2]])
        assert flatten(larger) is larger


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_matrix_dagger_explicit_matrices(lib):
    root = import_compat(lib)
    dagger = importlib.import_module(f"{lib}.physics.quantum.matrixutils").matrix_dagger
    for cls in (root.Matrix, root.ImmutableMatrix, root.SparseMatrix):
        value = cls([[1, root.I, 3], [2 + 3 * root.I, 4, 5]])
        assert dagger(value) == value.conjugate().transpose()
    for value in (None, 3, root.Symbol("x"), "bad"):
        with pytest.raises(TypeError, match="Expected sympy/numpy/scipy.sparse matrix"):
            dagger(value)


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_matrix_dagger_numpy_backend(lib):
    np = pytest.importorskip("numpy")
    module = importlib.import_module(f"{lib}.physics.quantum.matrixutils")
    value = np.array([[1j, 2], [3 + 4j, 5], [6, 7]])
    np.testing.assert_array_equal(
        module.matrix_dagger(value), value.conjugate().transpose()
    )


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_matrix_dagger_sparse_backend(lib):
    sparse = pytest.importorskip("scipy.sparse")
    np = pytest.importorskip("numpy")
    module = importlib.import_module(f"{lib}.physics.quantum.matrixutils")
    value = sparse.csr_matrix([[1j, 0], [3 + 4j, 5], [0, 7]])
    result = module.matrix_dagger(value)
    assert sparse.issparse(result)
    np.testing.assert_array_equal(
        result.toarray(), value.conjugate().transpose().toarray()
    )
