"""Utilities to deal with sympy.Matrix, numpy and scipy.sparse: SymPy
matrices go to the Rust core; numpy and scipy.sparse arrays are handed to
those libraries."""

import sympy_bela._sympy_bela as _r
from sympy_bela.matrices import MatrixBase

__all__ = [
    "flatten_scalar",
    "matrix_dagger",
    "matrix_tensor_product",
    "matrix_zeros",
    "numpy_ndarray",
    "numpy_to_sympy",
    "scipy_sparse_matrix",
    "scipy_sparse_to_sympy",
    "sympy_to_numpy",
    "sympy_to_scipy_sparse",
    "to_numpy",
    "to_scipy_sparse",
    "to_sympy",
]

try:
    import numpy as np
except ImportError:  # pragma: no cover - numpy is optional
    np = None

    class numpy_ndarray:
        pass
else:
    numpy_ndarray = np.ndarray

try:
    from scipy import sparse
except ImportError:
    sparse = None

    class scipy_sparse_matrix:
        pass
else:
    scipy_sparse_matrix = sparse.spmatrix


def _is_matrix(m):
    return isinstance(m, MatrixBase)


def _is_complex_scalar(m):
    from sympy_bela.core.expr import Expr
    from sympy_bela.core.numbers import I

    return isinstance(m, Expr) and (m.is_Number or m.is_NumberSymbol or m == I)


def sympy_to_numpy(m, **options):
    """Convert a SymPy Matrix/complex number to a numpy matrix or scalar."""
    if not np:
        raise ImportError
    dtype = options.get("dtype", "complex")
    if _is_matrix(m):
        return np.array(m.tolist(), dtype=dtype)
    if _is_complex_scalar(m):
        return complex(m)
    raise TypeError(f"Expected MatrixBase or complex scalar, got: {m!r}")


def sympy_to_scipy_sparse(m, **options):
    """Convert a SymPy Matrix/complex number to a numpy matrix or scalar."""
    if not np or not sparse:
        raise ImportError
    dtype = options.get("dtype", "complex")
    if _is_matrix(m):
        return sparse.csr_matrix(np.array(m.tolist(), dtype=dtype))
    if _is_complex_scalar(m):
        return complex(m)
    raise TypeError(f"Expected MatrixBase or complex scalar, got: {m!r}")


def scipy_sparse_to_sympy(m, **options):
    """Convert a scipy.sparse matrix to a SymPy matrix."""
    return MatrixBase(m.todense())


def numpy_to_sympy(m, **options):
    """Convert a numpy matrix to a SymPy matrix."""
    return MatrixBase(m)


def to_sympy(m, **options):
    """Convert a numpy/scipy.sparse matrix to a SymPy matrix."""
    from sympy_bela.core.expr import Expr

    if _is_matrix(m):
        return m
    if isinstance(m, numpy_ndarray):
        return numpy_to_sympy(m)
    if isinstance(m, scipy_sparse_matrix):
        return scipy_sparse_to_sympy(m)
    if isinstance(m, Expr):
        return m
    raise TypeError(f"Expected sympy/numpy/scipy.sparse matrix, got: {m!r}")


def to_numpy(m, **options):
    """Convert a sympy/scipy.sparse matrix to a numpy matrix."""
    from sympy_bela.core.expr import Expr

    dtype = options.get("dtype", "complex")
    if _is_matrix(m) or isinstance(m, Expr):
        return sympy_to_numpy(m, dtype=dtype)
    if isinstance(m, numpy_ndarray):
        return m
    if isinstance(m, scipy_sparse_matrix):
        return m.todense()
    raise TypeError(f"Expected sympy/numpy/scipy.sparse matrix, got: {m!r}")


def to_scipy_sparse(m, **options):
    """Convert a sympy/numpy matrix to a scipy.sparse matrix."""
    from sympy_bela.core.expr import Expr

    dtype = options.get("dtype", "complex")
    if _is_matrix(m) or isinstance(m, Expr):
        return sympy_to_scipy_sparse(m, dtype=dtype)
    if isinstance(m, numpy_ndarray):
        if not sparse:
            raise ImportError
        return sparse.csr_matrix(m)
    if isinstance(m, scipy_sparse_matrix):
        return m
    raise TypeError(f"Expected sympy/numpy/scipy.sparse matrix, got: {m!r}")


def matrix_eye(n, **options):
    """Get the version of eye and tensor_product for a given format."""
    from sympy_bela.matrices import eye

    format = options.get("format", "sympy")
    if format == "sympy":
        return eye(n)
    if format == "numpy":
        if not np:
            raise ImportError
        return np.array(np.eye(n, dtype="complex"))
    if format == "scipy.sparse":
        if not sparse:
            raise ImportError
        return sparse.eye(n, n, dtype="complex")
    raise NotImplementedError(f"Invalid format: {format!r}")


def matrix_zeros(m, n, **options):
    """ "Get a zeros matrix for a given format."""
    from sympy_bela.matrices import zeros

    format = options.get("format", "sympy")
    dtype = options.get("dtype", "float64")
    if format == "sympy":
        return zeros(m, n)
    if format == "numpy":
        if not np:
            raise ImportError
        return np.zeros((m, n), dtype=dtype)
    if format == "scipy.sparse":
        if not sparse:
            raise ImportError
        spmatrix = options.get("spmatrix", "csr")
        if spmatrix == "lil":
            return sparse.lil_matrix((m, n), dtype=dtype)
        if spmatrix == "csr":
            return sparse.csr_matrix((m, n), dtype=dtype)
        return None
    raise NotImplementedError(f"Invaild format: {format!r}")


def matrix_to_zero(e):
    """Convert a zero matrix to the scalar zero."""
    from sympy_bela.core.singleton import S
    from sympy_bela.matrices import zeros

    if _is_matrix(e):
        if zeros(*e.shape) == e:
            e = S.Zero
    elif isinstance(e, (numpy_ndarray, scipy_sparse_matrix)):
        if not np:
            raise ImportError
        dense = e.todense() if isinstance(e, scipy_sparse_matrix) else e
        if np.allclose(dense, np.zeros_like(dense)):
            return 0.0
    return e


# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

matrix_dagger = _r._native_function("matrix_dagger", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
flatten_scalar = _r._native_function("flatten_scalar", _sys.modules[__name__])


_sympy_tensor_product = _r._native_function(
    "_sympy_tensor_product", _sys.modules[__name__]
)
_numpy_tensor_product = _r._native_function(
    "_numpy_tensor_product", _sys.modules[__name__]
)
_scipy_sparse_tensor_product = _r._native_function(
    "_scipy_sparse_tensor_product", _sys.modules[__name__]
)

# Shared-table operations (scaffolded by just/native/new_op.py).
matrix_tensor_product = _r._native_function(
    "matrix_tensor_product", _sys.modules[__name__]
)
