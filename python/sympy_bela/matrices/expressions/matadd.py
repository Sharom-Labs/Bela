"""``MatAdd``, a sum of matrices (``sympy.matrices.expressions.matadd``)."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela.core import Add, sympify
from sympy_bela.core.add import add
from sympy_bela.matrices.expressions.matexpr import MatrixExpr
from sympy_bela.matrices.expressions.special import GenericZeroMatrix

__all__ = ["MatAdd"]


def _warn_check(cls):
    from sympy_bela.utilities.exceptions import sympy_deprecation_warning

    sympy_deprecation_warning(
        f"Passing check to {cls.__name__} is deprecated and the check argument "
        "will be removed in a future version.",
        deprecated_since_version="1.11",
        active_deprecations_target="remove-check-argument-from-matrix-operations",
        stacklevel=4,
    )


def _assoc_new(cls, args, evaluate, check, _sympify):
    """``MatAdd(*args)`` and ``MatMul(*args)``."""
    if _sympify:
        args = [sympify(a) for a in args]
    if check is not None:
        _warn_check(cls)
    return _r._mat_new(cls.__name__, list(args), bool(evaluate), check is not False)


class MatAdd(MatrixExpr, Add):
    """A sum of matrix expressions: ``MatAdd(A, B)``."""

    __slots__ = ()
    is_MatAdd = True

    def __new__(cls, *args, evaluate=False, check=None, _sympify=True):
        return _assoc_new(cls, args, evaluate, check, _sympify)


MatAdd.identity = GenericZeroMatrix()

_r._register_more({"MatAdd": MatAdd})

# Matrix expressions are summed by ``MatAdd``, also with scalars.
MatrixExpr._add_handler = property(lambda self: MatAdd)
add.register_handlerclass((Add, MatAdd), MatAdd)
_r._native_install(MatAdd, "MatAdd")
combine = _r._native_function("matadd.combine", sys.modules[__name__])
merge_explicit = _r._native_function("matadd.merge_explicit", sys.modules[__name__])
