"""SymPy's ``ExpressionDomain`` and ``EX``
(``sympy.polys.domains.expressiondomain``)."""

from sympy_bela._sympy_bela.polys.domains import Expression
from sympy_bela.polys.domains.characteristiczero import CharacteristicZero
from sympy_bela.polys.domains.field import Field
from sympy_bela.polys.domains.simpledomain import SimpleDomain

__all__ = ["ExpressionDomain"]


class ExpressionDomain(Field, CharacteristicZero, SimpleDomain):
    """Expressions as domain elements, kept simplified."""

    __slots__ = ()
    _kind = "EX"
    rep = "EX"
    alias = "EX"
    Expression = Expression


EX = ExpressionDomain()
