"""SymPy's ``sympy.core.sympify``: converting Python values to expressions.

``sympify``, ``_sympify``, ``kernS`` and the converter registries
(``converter``, ``_sympy_converter``) are Rust
(``sympy_bela._sympy_bela.core.sympify``); the exception classes and the
``CantSympify`` mixin are Python classes, for users to catch and subclass.
"""

from __future__ import annotations

from sympy_bela._sympy_bela.core.sympify import *
from sympy_bela._sympy_bela.core.sympify import _sympify_error_str


class SympifyError(ValueError):
    """Raised when a value can't be converted to an expression."""

    def __init__(self, expr, base_exc=None):
        self.expr = expr
        self.base_exc = base_exc

    def __str__(self):
        return _sympify_error_str(self)


class _NotSupported(SympifyError, NotImplementedError):
    """A conversion SymPy makes to a class bela doesn't have yet (as
    ``set`` to ``FiniteSet``): a NotImplementedError, and a SympifyError so
    that callers falling back on a failed sympify still do."""

    def __str__(self):
        return str(self.expr)


class CantSympify:
    """A mixin for classes whose instances ``sympify`` must reject."""

    __slots__ = ()


# The core modules after this one, loaded in order.
__import__("sympy_bela.core.decorators")


# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

from sympy_bela import _sympy_bela as _r

kernS = _r._native_function("kernS", _sys.modules[__name__])
