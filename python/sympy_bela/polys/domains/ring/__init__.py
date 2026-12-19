"""SymPy's ``Ring`` (``sympy.polys.domains.ring``)."""

from sympy_bela import _sympy_bela as _r
from sympy_bela.polys.domains.domain import Domain

__all__ = ["Ring"]


class Ring(Domain):
    """A ring domain."""

    __slots__ = ()

    def free_module(self, rank):
        """Generate a free module of rank ``rank`` over self."""
        raise NotImplementedError

    def __truediv__(self, e):
        return self.quotient_ring(e)


_r._native_install(Ring, "Ring")
