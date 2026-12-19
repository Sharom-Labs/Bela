"""SymPy's ``ExpressionRawDomain`` and ``EXRAW``
(``sympy.polys.domains.expressionrawdomain``)."""

from sympy_bela.core.sympify import sympify  # noqa: F401 - live source binding
from sympy_bela.polys.domains.characteristiczero import CharacteristicZero
from sympy_bela.polys.domains.field import Field
from sympy_bela.polys.domains.simpledomain import SimpleDomain

__all__ = ["ExpressionRawDomain"]


class ExpressionRawDomain(Field, CharacteristicZero, SimpleDomain):
    """Expressions as domain elements, without simplification."""

    __slots__ = ()
    _kind = "EXRAW"
    rep = "EXRAW"
    alias = "EXRAW"


EXRAW = ExpressionRawDomain()


# Shared-table operations (scaffolded by just/native/new_op.py).
from sympy_bela import _sympy_bela as _r

_r._native_install(ExpressionRawDomain, "ExpressionRawDomain")
