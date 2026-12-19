"""SymPy's quotient rings ``R/I`` (``sympy.polys.domains.quotientring``);
Rust (``sympy_bela._sympy_bela.polys.agca``)."""

from sympy_bela._sympy_bela.polys.agca import QuotientRingElement
from sympy_bela.polys.domains.old_polynomialring import _AgcaRing

__all__ = ["QuotientRingElement"]


class QuotientRing(_AgcaRing):
    """``QuotientRing(ring, ideal)``."""

    __slots__ = ()
    _kind = "Quot"
    dtype = QuotientRingElement


from sympy_bela import _sympy_bela as _r

_r._native_install(QuotientRing, "QuotientRing")
