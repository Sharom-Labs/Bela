"""SymPy's ``PolynomialRing`` (``sympy.polys.domains.polynomialring``)."""

from sympy_bela.polys.domains.compositedomain import CompositeDomain
from sympy_bela.polys.domains.domain import _native_attrs
from sympy_bela.polys.domains.ring import Ring

__all__ = ["PolynomialRing"]


class PolynomialRing(Ring, CompositeDomain):
    """``K[x, ...]``: ``PolynomialRing(domain_or_ring, symbols=None, order=None)``."""

    __slots__ = ()
    _kind = "Poly"

    @property
    def dtype(self):
        return self.ring.dtype


_native_attrs(PolynomialRing, "order")


def _factorial(self, a):
    """Returns factorial of ``a``."""
    return self.dtype(self.domain.factorial(a))


PolynomialRing.factorial = _factorial
