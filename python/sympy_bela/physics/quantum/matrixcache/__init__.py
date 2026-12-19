"""A cache for storing small matrices in multiple formats: the gates' target
matrices are built by the Rust core (``gate::matrices``)."""

import sympy_bela._sympy_bela as _r
from sympy_bela import _physics_native as _qn
from sympy_bela.matrices import Matrix
from sympy_bela.physics.quantum._native import q_fn as _q_fn
from sympy_bela.physics.quantum.matrixutils import to_numpy, to_scipy_sparse, to_sympy  # noqa: F401

__all__ = ["MatrixCache", "matrix_cache", "sqrt2_inv"]


class MatrixCache:
    """A cache for small matrices in different formats.

    This class takes small matrices in the standard ``sympy.Matrix`` format,
    and then converts these to both ``numpy.matrix`` and
    ``scipy.sparse.csr_matrix`` matrices. These matrices are then stored for
    future recovery.
    """


_r._native_install(MatrixCache, "MatrixCache")


sqrt2_inv = _qn.q_call("sqrt2_inv")

matrix_cache = MatrixCache()


# The source populates this one module-level cache eagerly. Matrix values come
# from the existing Rust gate kernels; no second cache or fallback registry.
for _name in (
    "eye2",
    "op11",
    "op00",
    "op10",
    "op01",
    "X",
    "Y",
    "Z",
    "S",
    "T",
    "H",
    "Hsqrt2",
    "SWAP",
    "ZX",
    "ZY",
):
    matrix_cache.cache_matrix(_name, Matrix(_q_fn("get_matrix", _name, "sympy")))
del _name
