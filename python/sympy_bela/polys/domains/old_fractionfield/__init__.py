"""SymPy's old fraction field (``sympy.polys.domains.old_fractionfield``),
with ``DMF`` elements; Rust (``sympy_bela._sympy_bela.polys.agca``)."""

from sympy_bela.polys.polyclasses import DMF

from sympy_bela.polys.domains.compositedomain import CompositeDomain
from sympy_bela.polys.domains.domain import _install_as
from sympy_bela.polys.domains.field import Field

__all__ = ["FractionField"]


class FractionField(Field, CompositeDomain):
    """``K(x, ...)``: ``FractionField(dom, *gens)``."""

    __slots__ = ()

    _kind = "OldFrac"
    dtype = DMF


_install_as(FractionField, "OldFractionField")
