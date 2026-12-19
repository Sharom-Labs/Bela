"""Resolvent presentation helpers, served by the shared operation table."""

import sys

from sympy_bela import _sympy_bela as _r

s_vars = _r._native_function("s_vars", sys.modules[__name__])
wrap = _r._native_function("wrap", sys.modules[__name__])

__all__ = ["s_vars", "wrap"]


# Shared-table operations (scaffolded by just/native/new_op.py).
get_resolvent_by_lookup = _r._native_function(
    "get_resolvent_by_lookup", sys.modules[__name__]
)
