"""SymPy's ``ComplexField`` and ``CC`` (``sympy.polys.domains.complexfield``)."""

from sympy_bela.polys.domains.characteristiczero import CharacteristicZero
from sympy_bela.polys.domains.domain import _native_attrs
from sympy_bela.polys.domains.field import Field
from sympy_bela.polys.domains.simpledomain import SimpleDomain

__all__ = ["ComplexField"]


class ComplexField(Field, CharacteristicZero, SimpleDomain):
    """Complex floats: ``ComplexField(prec=53, dps=None)``."""

    __slots__ = ()
    _kind = "CC"
    rep = "CC"
    alias = "CC"


CC = ComplexField()


_native_attrs(ComplexField, "dps", "precision", "tolerance", "has_default_precision")
