"""SymPy's ``Field`` (``sympy.polys.domains.field``)."""

from sympy_bela.polys.domains.ring import Ring

__all__ = ["Field"]


class Field(Ring):
    """A field domain."""

    __slots__ = ()
