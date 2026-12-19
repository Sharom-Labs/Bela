"""SymPy's ``RationalField`` and ``QQ`` (``sympy.polys.domains.rationalfield``)."""

from sympy_bela.polys.domains.characteristiczero import CharacteristicZero
from sympy_bela.polys.domains.field import Field
from sympy_bela.polys.domains.simpledomain import SimpleDomain

__all__ = ["RationalField"]


class RationalField(Field, CharacteristicZero, SimpleDomain):
    """The field of rationals ``QQ``; its elements are ``PythonMPQ``s."""

    __slots__ = ()
    _kind = "QQ"
    rep = "QQ"
    alias = "QQ"


QQ = RationalField()
