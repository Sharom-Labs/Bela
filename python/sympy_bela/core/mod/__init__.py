"""SymPy's ``sympy.core.mod``: ``Mod``."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.core.function import DefinedFunction
from sympy_bela.kind import NumberKind


class Mod(DefinedFunction):
    """``Mod(p, q)``: ``p`` modulo ``q``, with Python's convention that
    the remainder has the sign of the divisor."""

    __slots__ = ()
    kind = NumberKind


_r._native_install(Mod, "Mod")

# The core modules after this one, loaded in order before the names
# used from them are imported.
__import__("sympy_bela.core.cache")
