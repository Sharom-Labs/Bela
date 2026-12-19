"""Dense matrix tensor-product errors identify the complete input sequence."""

import importlib

import pytest
import sympy
import sympy_bela.sympy as sympy_bela
from compat_imports import import_compat


@pytest.mark.parametrize("operation", ["TensorProduct", "matrix_tensor_product"])
@pytest.mark.parametrize("size", [1, 2])
@pytest.mark.parametrize("invalid", ["none", "integer", "float", "symbol", "boolean"])
def test_matrix_tensor_product_error_payload(operation, size, invalid):
    def run(M):
        namespace = importlib.import_module(
            M.__name__
            + ".physics.quantum"
            + (".matrixutils" if operation == "matrix_tensor_product" else "")
        )
        value = {
            "none": None,
            "integer": M.Integer(3),
            "float": M.Float("1.0"),
            "symbol": M.Symbol("x"),
            "boolean": False,
        }[invalid]
        try:
            result = getattr(namespace, operation)(M.eye(size), value, M.eye(1))
            return "ok", M.srepr(result)
        except Exception as error:  # noqa: BLE001
            return "err", type(error).__name__, str(error), repr(error.args)

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("invalid", [1.0, "raw", [1.0, "x"], {"x": 1.0}, (1.0, "x")])
def test_matrixutils_retains_raw_argument_repr(invalid):
    def run(M):
        namespace = importlib.import_module(M.__name__ + ".physics.quantum.matrixutils")
        try:
            namespace.matrix_tensor_product(M.eye(2), invalid)
        except Exception as error:  # noqa: BLE001
            return type(error).__name__, str(error), repr(error.args)
        raise AssertionError("invalid matrix operand was accepted")

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("operation", ["TensorProduct", "matrix_tensor_product"])
@pytest.mark.parametrize("immutable", [False, True])
def test_valid_matrix_tensor_product_transport(operation, immutable):
    def run(M):
        namespace = importlib.import_module(
            M.__name__
            + ".physics.quantum"
            + (".matrixutils" if operation == "matrix_tensor_product" else "")
        )
        first = M.Matrix([[1, 2], [3, 4]])
        constructor = M.ImmutableMatrix if immutable else M.Matrix
        second = constructor([[0], [1]])
        return M.srepr(getattr(namespace, operation)(first, second))

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("family", ["numpy", "sparse"])
def test_tensor_product_preserves_host_array_carriers(family):
    np = pytest.importorskip("numpy")
    constructor = np.array
    if family == "sparse":
        constructor = pytest.importorskip("scipy.sparse").csr_matrix

    def run(M):
        Q = importlib.import_module(M.__name__ + ".physics.quantum")
        result = Q.TensorProduct(constructor([[1, 2]]), constructor([[3], [4]]))
        values = result.toarray() if family == "sparse" else result
        return type(result).__module__, type(result).__name__, values.tolist()

    assert run(sympy_bela) == run(sympy)


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_dense_and_immutable_products(lib):
    root = import_compat(lib)
    mu = importlib.import_module(f"{lib}.physics.quantum.matrixutils")
    left = root.Matrix([[1, 2], [3, 4]])
    right = root.Matrix([[0, 1], [1, 0]])
    out = mu.matrix_tensor_product(left, right)
    assert out == root.Matrix([[0, 1, 0, 2], [1, 0, 2, 0], [0, 3, 0, 4], [3, 0, 4, 0]])
    assert isinstance(out, root.MutableDenseMatrix)
    assert mu.matrix_tensor_product(left) is left
    frozen = root.ImmutableMatrix(right)
    assert isinstance(mu.matrix_tensor_product(left, frozen), root.ImmutableDenseMatrix)
    assert isinstance(mu.matrix_tensor_product(frozen, left), root.ImmutableDenseMatrix)
    assert mu.matrix_tensor_product(None, left) is None
    with pytest.raises(IndexError, match="tuple index out of range"):
        mu.matrix_tensor_product()


@pytest.mark.parametrize("shape", [(0, 0), (0, 2), (2, 0)])
def test_empty_axis_product_is_empty(shape):
    # SymPy 1.14 raises IndexError/UnboundLocalError here; the product of an
    # empty matrix is the empty matrix of the scaled shape.
    from sympy_bela.sympy.physics.quantum.matrixutils import matrix_tensor_product as native

    result = native(sympy_bela.zeros(*shape), sympy_bela.eye(2))
    assert result.shape == (shape[0] * 2, shape[1] * 2)
    assert list(result) == []
    assert isinstance(result, sympy_bela.MutableDenseMatrix)


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_matrix_class_priority(lib):
    root = import_compat(lib)
    mu = importlib.import_module(f"{lib}.physics.quantum.matrixutils")
    classes = (
        root.Matrix,
        root.ImmutableMatrix,
        root.SparseMatrix,
        root.ImmutableSparseMatrix,
    )
    for left in classes:
        for right in classes:
            a, b = left([[2]]), right([[3]])
            out = mu.matrix_tensor_product(a, b)
            expected_class = max(
                (a, b), key=lambda value: value._class_priority
            ).__class__
            assert out.__class__ is expected_class
            assert out[0, 0] == 6


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_numpy_backend(lib):
    np = pytest.importorskip("numpy")
    mu = importlib.import_module(f"{lib}.physics.quantum.matrixutils")
    a = np.array([[1, 2], [3, 4]])
    b = np.array([[0, 1], [1, 0]])
    assert mu.matrix_tensor_product(a) is a
    assert np.array_equal(mu.matrix_tensor_product(a, b, a), np.kron(np.kron(a, b), a))


@pytest.mark.parametrize("lib", ["sympy", "sympy_bela"])
def test_sparse_backend(lib):
    np = pytest.importorskip("numpy")
    sparse = pytest.importorskip("scipy.sparse")
    mu = importlib.import_module(f"{lib}.physics.quantum.matrixutils")
    a = sparse.csc_matrix([[1, 2], [3, 4]])
    b = sparse.coo_matrix([[0, 1], [1, 0]])
    result = mu.matrix_tensor_product(a, b)
    assert sparse.isspmatrix_csr(result)
    assert np.array_equal(result.toarray(), np.kron(a.toarray(), b.toarray()))
