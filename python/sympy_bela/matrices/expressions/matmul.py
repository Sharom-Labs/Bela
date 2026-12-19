"""``MatMul``, a product of matrices (``sympy.matrices.expressions.matmul``)."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.core import Mul
from sympy_bela.core.mul import mul
from sympy_bela.matrices.expressions.matadd import _assoc_new
from sympy_bela.matrices.expressions.matexpr import MatrixExpr
from sympy_bela.matrices.expressions.special import GenericIdentity
from sympy_bela.strategies import unpack  # noqa: F401

__all__ = ["MatMul"]


class MatMul(MatrixExpr, Mul):
    """A product of matrix expressions (and scalars): ``MatMul(A, B)``."""

    __slots__ = ()
    is_MatMul = True

    def __new__(cls, *args, evaluate=False, check=None, _sympify=True):
        return _assoc_new(cls, args, evaluate, check, _sympify)


MatMul.identity = GenericIdentity()


_r._register_more({"MatMul": MatMul})

# Matrix expressions are multiplied by ``MatMul``, also with scalars.
MatrixExpr._mul_handler = property(lambda self: MatMul)
mul.register_handlerclass((Mul, MatMul), MatMul)
_r._native_install(MatMul, "MatMul")

distribute_monom = _r._native_function("distribute_monom", sys.modules[__name__])
any_zeros = _r._native_function("any_zeros", sys.modules[__name__])
remove_ids = _r._native_function("remove_ids", sys.modules[__name__])
factor_in_front = _r._native_function("factor_in_front", sys.modules[__name__])
combine_one_matrices = _r._native_function(
    "combine_one_matrices", sys.modules[__name__]
)
combine_powers = _r._native_function("combine_powers", sys.modules[__name__])
merge_explicit = _r._native_function("matmul.merge_explicit", sys.modules[__name__])
combine_permutations = _r._native_function(
    "combine_permutations", sys.modules[__name__]
)
only_squares = _r._native_function("only_squares", sys.modules[__name__])
refine_MatMul = _r._native_function("refine_MatMul", sys.modules[__name__])
