"""SymPy's old polynomial rings (``sympy.polys.domains.old_polynomialring``):
``GlobalPolynomialRing`` (elements ``DMP``) and
``GeneralizedPolynomialRing`` (elements ``DMF``, the ring localised by a
local order). The rings and their arithmetic are Rust
(``sympy_bela._sympy_bela.polys.agca``)."""

from sympy_bela._sympy_bela.polys import agca as _agca
from sympy_bela.polys.polyclasses import DMF, DMP

from sympy_bela.polys.domains.compositedomain import CompositeDomain
from sympy_bela.polys.domains.ring import Ring

__all__ = [
    "GlobalPolynomialRing",
    "PolynomialRing",
    "PolynomialRingBase",
]


class _AgcaRing(Ring):
    """The ``Ring`` methods of the old rings and quotient rings."""

    __slots__ = ()

    def poly_ring(self, *gens):
        raise NotImplementedError("nested domains not allowed")

    def frac_field(self, *gens):
        raise NotImplementedError("nested domains not allowed")


class PolynomialRingBase(_AgcaRing, CompositeDomain):
    """The base of the old polynomial rings."""

    __slots__ = ()
    default_order = "grevlex"

    def _vector_to_sdm(self, v, order):
        return _agca._vector_to_sdm(self, v, order)

    def _sdm_to_dics(self, s, n):
        return _agca._sdm_to_dics(self, s, n)

    def _sdm_to_vector(self, s, n):
        return _agca._sdm_to_vector(self, s, n)


from sympy_bela import _sympy_bela as _r

_r._native_install(PolynomialRingBase, "PolynomialRingBase")


class GlobalPolynomialRing(PolynomialRingBase):
    """``K[x, ...]`` with a global order."""

    __slots__ = ()
    _kind = "GlobalPoly"
    dtype = DMP


class GeneralizedPolynomialRing(PolynomialRingBase):
    """``K[x, ...]`` localised at the units of a local order."""

    __slots__ = ()
    _kind = "LocalPoly"
    dtype = DMF


_r._native_install(GlobalPolynomialRing, "GlobalPolynomialRing")
_r._native_install(GeneralizedPolynomialRing, "GeneralizedPolynomialRing")


def PolynomialRing(dom, *gens, **opts):
    """The old polynomial ring ``dom[gens]``, global or local by its
    ``order``."""
    return _agca._old_poly_ring(dom, *gens, **opts)
