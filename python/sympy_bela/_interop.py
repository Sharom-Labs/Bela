"""Private structural conversions for differential tests and timings."""

import sys

from sympy_bela._sympy import from_sympy as _from_package
from sympy_bela._sympy import to_sympy as _to_package
from sympy_bela._sympy_bela import Expression as _Expression
from sympy_bela._sympy_bela import to_sympy as _to_view

__all__ = ["from_sympy_package", "to_sympy_package"]


def _package():
    import sympy

    if sympy is sys.modules.get("sympy_bela.sympy") or getattr(
        sympy, "__bela__", False
    ):
        raise ImportError(
            "use real SymPy in a process without sympy_bela.auto or install_as_sympy()"
        )
    return sympy


def to_sympy_package(e):
    """Rebuild a bela expression as an object of the real SymPy package."""
    _package()
    return _to_package(_to_view(e) if isinstance(e, _Expression) else e)


def from_sympy_package(obj):
    """Rebuild a real SymPy expression or matrix on the bela engine.

    Scalar expressions and matrices retain their dialect
    class so mutable and immutable matrices can both round-trip.
    """
    sympy = _package()
    if isinstance(obj, sympy.MatrixBase):
        return _from_package(obj)
    if not isinstance(obj, sympy.Basic):
        raise TypeError(f"expected a real SymPy expression, got {type(obj).__name__}")
    return _from_package(obj)
