"""SymPy's ``SimpleDomain`` (``sympy.polys.domains.simpledomain``)."""

from sympy_bela.polys.domains.domain import Domain

__all__ = ["SimpleDomain"]


class SimpleDomain(Domain):
    """A domain that isn't composite."""

    __slots__ = ()


from sympy_bela import _sympy_bela as _r

_r._native_install(SimpleDomain, "SimpleDomain")
