"""SymPy's ``FractionField`` (``sympy.polys.domains.fractionfield``)."""

from sympy_bela.polys.domains.compositedomain import CompositeDomain
from sympy_bela.polys.domains.domain import _native_attrs
from sympy_bela.polys.domains.field import Field

__all__ = ["FractionField"]


class FractionField(Field, CompositeDomain):
    """``K(x, ...)``: ``FractionField(domain_or_field, symbols=None, order=None)``."""

    __slots__ = ()
    _kind = "Frac"

    @property
    def dtype(self):
        return self.field.dtype


_native_attrs(FractionField, "order")
