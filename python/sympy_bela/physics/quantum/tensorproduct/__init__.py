"""Abstract tensor product."""

from sympy_bela import _physics_native as _qn
from sympy_bela.core.expr import Expr
from sympy_bela.physics.quantum.matrixutils import matrix_tensor_product
from sympy_bela.physics.quantum.qexpr import _r, _Registered
from sympy_bela.sympy import Mul  # noqa: F401 - live binding used by native flatten
from sympy_bela.utilities.exceptions import sympy_deprecation_warning

__all__ = ["TensorProduct", "tensor_product_simp"]

_combined_printing = False


def combined_tensor_printing(combined):
    """Set flag controlling whether tensor products of states should be
    printed as a combined bra/ket or as an explicit tensor product of
    different bra/kets."""
    global _combined_printing
    _combined_printing = combined


class TensorProduct(_Registered, Expr):
    """The tensor product of two or more arguments."""

    _q_role = "TensorProduct"
    is_commutative = False

    def __new__(cls, *args):
        from sympy_bela.matrices import ImmutableMatrix, Matrix
        from sympy_bela.physics.quantum.matrixutils import (
            numpy_ndarray,
            scipy_sparse_matrix,
        )

        # Dispatch host matrix/array carriers before expression sympification,
        # preserving their mutability and their library's result type.
        if isinstance(
            args[0], (Matrix, ImmutableMatrix, numpy_ndarray, scipy_sparse_matrix)
        ):
            return matrix_tensor_product(*args)
        return _qn.q_new(cls, args)

    def _eval_rewrite(self, rule, args, **hints):
        return TensorProduct(*args).expand(tensorproduct=True)

    def _eval_expand_tensorproduct(self, **hints):
        return _qn.q_call("expand_tensorproduct", self)


_r._q_register(TensorProduct)
_r._native_install(TensorProduct, "TensorProduct")


def _deprecated(name, done):
    sympy_deprecation_warning(
        f"""
        {name} has been deprecated. The transformations
        performed by this function are now done automatically when
        tensor products are {done}.
        """,
        deprecated_since_version="1.14",
        active_deprecations_target="deprecated-tensorproduct-simp",
        stacklevel=4,
    )


def tensor_product_simp_Mul(e):
    _deprecated("tensor_product_simp_Mul", "multiplied")
    return e


def tensor_product_simp_Pow(e):
    _deprecated("tensor_product_simp_Pow", "exponentiated")
    return e


def tensor_product_simp(e, **hints):
    _deprecated("tensor_product_simp", "combined")
    return e
