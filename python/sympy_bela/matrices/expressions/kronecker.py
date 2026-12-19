"""``KroneckerProduct`` (``sympy.matrices.expressions.kronecker``)."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela import _physics_native as _qn
from sympy_bela.core import sympify
from sympy_bela.matrices.expressions.matexpr import MatrixExpr

__all__ = ["KroneckerProduct", "combine_kronecker", "kronecker_product"]


kronecker_product = _r._native_function("kronecker_product", sys.modules[__name__])


def matrix_kronecker_product(*matrices):
    """Compute the Kronecker product of a sequence of SymPy Matrices: of
    the class of the highest priority among them."""
    from sympy_bela.matrices import ImmutableDenseMatrix, Matrix, MatrixBase

    if not all(isinstance(m, MatrixBase) for m in matrices):
        raise TypeError(f"Sequence of Matrices expected, got: {matrices!r}")
    r = _qn.q_call("matrix_tensor_product", *matrices)
    if any(isinstance(m, ImmutableDenseMatrix) for m in matrices):
        return r
    return Matrix(r)


# Identity anchor for native compositions; rebinding the public helper stays live.
_native_matrix_kronecker_reference = matrix_kronecker_product


class KroneckerProduct(MatrixExpr):
    """The Kronecker product, unevaluated: ``KroneckerProduct(A, B)``."""

    __slots__ = ()
    is_KroneckerProduct = True

    def __new__(cls, *args, check=True):
        return _r._mat_new("KroneckerProduct", [sympify(a) for a in args], False, check)


_r._register_more({"KroneckerProduct": KroneckerProduct})
_r._native_install(KroneckerProduct, "KroneckerProduct")

combine_kronecker = _r._native_function("combine_kronecker", sys.modules[__name__])

validate = _r._native_function("validate", sys.modules[__name__])
