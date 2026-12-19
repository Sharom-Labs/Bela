"""SymPy's ``CharacteristicZero``
(``sympy.polys.domains.characteristiczero``)."""

from sympy_bela.polys.domains.domain import Domain

__all__ = ["CharacteristicZero"]


class CharacteristicZero(Domain):
    """A domain of characteristic zero."""

    __slots__ = ()
