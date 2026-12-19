"""SymPy's ``ModularInteger`` (``sympy.polys.domains.modularinteger``): the
elements of ``GF(p)``."""

from sympy_bela._sympy_bela import _native_install
from sympy_bela._sympy_bela.polys.domains import ModularInteger

__all__ = ["ModularInteger"]

_native_install(ModularInteger, "ModularInteger")
