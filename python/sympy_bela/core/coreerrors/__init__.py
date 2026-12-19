"""SymPy's ``sympy.core.coreerrors``: the exceptions of ``sympy.core``."""

from __future__ import annotations

from collections.abc import Callable


class BaseCoreError(Exception):
    """Base class for core related exceptions."""


class NonCommutativeExpression(BaseCoreError):
    """Raised when expression didn't have commutative property."""


class LazyExceptionMessage:
    """An exception message computed only when the error is rendered."""

    callback: Callable[[], str]

    def __init__(self, callback: Callable[[], str]):
        self.callback = callback

    def __str__(self):
        return self.callback()
