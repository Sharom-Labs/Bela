"""SymPy's ``FiniteField``, ``FF`` and ``GF``
(``sympy.polys.domains.finitefield``)."""

from sympy_bela import _sympy_bela as _r
from sympy_bela._sympy_bela.polys.domains import ModularInteger as _ModularInteger
from sympy_bela.polys.domains.domain import _native_attrs
from sympy_bela.polys.domains.field import Field
from sympy_bela.polys.domains.simpledomain import SimpleDomain

__all__ = ["FiniteField"]


class FiniteField(Field, SimpleDomain):
    """The finite field ``GF(p)``: ``FiniteField(mod, symmetric=True)``."""

    __slots__ = ()
    _kind = "FF"
    rep = "FF"
    alias = "FF"


FF = GF = FiniteField

# The elements' own operations (`ModularInteger.invert`, ...).
_r._native_install(_ModularInteger, "ModularInteger")


_native_attrs(FiniteField, "dom", "mod")
