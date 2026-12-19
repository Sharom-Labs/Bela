"""``array_derive``: derivatives (gradients) of array expressions
(``sympy.tensor.array.expressions.arrayexpr_derivatives``), native."""

import sympy_bela._sympy_bela as _r

__all__ = ["array_derive", "matrix_derive"]


def array_derive(expr, x):
    """Derivatives (gradients) for array expressions."""
    return _r._native_function("_slim_te1_arrexpr_fn")("array_derive", expr, x)


def matrix_derive(expr, x):
    """The derivative of a matrix expression by a matrix, as a matrix
    expression where it can be one."""
    return _r._native_function("_slim_te1_arrexpr_fn")("matrix_derive", expr, x)
