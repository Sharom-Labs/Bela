"""SymPy's ``sympy.core.operations``: associative operations (defined in
``sympy_bela.core._operations``, ahead of the Boolean functions that are lattice
operations too)."""

from __future__ import annotations

from sympy_bela.core._operations import (  # noqa: F401
    _HOOK_BASES,
    AssocOp,
    AssocOpDispatcher,
    LatticeOp,
    ShortCircuit,
)

# The core modules after this one, loaded in order before the names
# used from them are imported.
__import__("sympy_bela.core.add")
