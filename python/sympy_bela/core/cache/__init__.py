"""SymPy's ``sympy.core.cache``."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
from sympy_bela._sympy_bela.core.cache import cached_property, cacheit, lazy_function  # noqa: F401

# The shared native operation: the engine's memos, then the binding's
# (cached constructors' objects, `cacheit`). As in SymPy, the CRootOf
# interval caches and `factor_cache` are kept.
clear_cache = _r._native_function("clear_cache", sys.modules[__name__])


# The core modules after this one, loaded in order before the names
# used from them are imported.
__import__("sympy_bela.core.exprtools")


def _getenv(key, default=None):
    from os import getenv

    return getenv(key, default)


# SYMPY_USE_CACHE=yes/no/debug and SYMPY_CACHE_SIZE, read as SymPy's.
USE_CACHE = _getenv("SYMPY_USE_CACHE", "yes").lower()
scs = _getenv("SYMPY_CACHE_SIZE", "1000")
SYMPY_CACHE_SIZE = None if scs.lower() == "none" else int(scs)


class _cache(list):
    """List of cached functions."""


_r._native_install(_cache, "_cache")
