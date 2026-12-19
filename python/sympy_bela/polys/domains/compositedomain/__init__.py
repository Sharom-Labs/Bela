"""SymPy's ``CompositeDomain`` (``sympy.polys.domains.compositedomain``)."""

from sympy_bela import _sympy_bela as _r
from sympy_bela.polys.domains.domain import Domain, _native_attrs

__all__ = ["CompositeDomain"]


class CompositeDomain(Domain):
    """A domain over another one (``K[x]``, ``K(x)``)."""

    __slots__ = ()


_native_attrs(CompositeDomain, "domain", "gens", "ngens", "symbols")
_r._native_install(CompositeDomain, "CompositeDomain")
