"""Group constructions (``sympy.combinatorics.group_constructs``)."""

import sys

import sympy_bela._sympy_bela as _r
import sympy_bela.combinatorics.perm_groups  # noqa: F401  (registers the classes)

__all__ = ["DirectProduct"]

DirectProduct = _r._native_function("DirectProduct", sys.modules[__name__])
