"""SymPy's ``IntegerRing`` and ``ZZ`` (``sympy.polys.domains.integerring``)."""

from sympy_bela.polys.domains.characteristiczero import CharacteristicZero
from sympy_bela.polys.domains.ring import Ring
from sympy_bela.polys.domains.simpledomain import SimpleDomain

__all__ = ["IntegerRing"]


class IntegerRing(Ring, CharacteristicZero, SimpleDomain):
    """The ring of integers ``ZZ``; its elements are Python ints."""

    __slots__ = ()
    _kind = "ZZ"
    rep = "ZZ"
    alias = "ZZ"


ZZ = IntegerRing()
