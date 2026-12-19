"""Private bridge for engine tooling and the numeric evaluator."""

import sys
from functools import wraps

from sympy_bela._sympy_bela import (
    Expression,
    _native_function,
    add,
    evaluate_floats,
    func,
    jacobian,
    mul,
    post_order,
    pow,
)
from sympy_bela._sympy_bela import xreplace as _xreplace
from sympy_bela.core.expr import Expr

__all__ = [
    "add",
    "compile_numeric",
    "evaluate_floats",
    "func",
    "jacobian",
    "mul",
    "post_order",
    "pow",
    "xreplace",
]

pure = _native_function("pure", sys.modules[__name__])
compile_numeric = _native_function("compile_numeric", sys.modules[__name__])
_pure_cache_hits = _native_function("_pure_cache_hits", sys.modules[__name__])


def _pure_wrapper(hook):
    """Runtime forwarding for callables that cannot hold an attribute."""

    @wraps(hook)
    def wrapped(*args, **kwargs):
        return hook(*args, **kwargs)

    return wrapped


def xreplace(expr, mapping):
    """Structural replacement over one or many engine roots."""
    if isinstance(expr, (Expression, Expr)):
        return _xreplace([expr], mapping)[0]
    return _xreplace(list(expr), mapping)
