"""``VectorKind``, the kind of vectors, in bela's Python kind system."""

from sympy_bela.core import Mul

# NumberKind is the module global VectorKind.__new__ captures as its default.
from sympy_bela.kind import Kind, NumberKind, _NumberKind  # noqa: F401

__all__ = ["VectorKind"]


class VectorKind(Kind):
    """The kind of vectors, with the kind of their elements (by default
    ``NumberKind``): ``C.i.kind`` is ``VectorKind(NumberKind)``."""

    def __repr__(self):
        return f"VectorKind({self.element_kind})"


@Mul._kind_dispatcher.register(_NumberKind, VectorKind)
def _number_times_vector(a, b):
    """A number times a vector is a vector of the elements' product kind."""
    number, vector = (a, b) if isinstance(b, VectorKind) else (b, a)
    return VectorKind(Mul._kind_dispatcher(number, vector.element_kind))


# Shared-table operations: `__new__` with its captured default (G28).
from sympy_bela import _sympy_bela as _r

_r._native_install(VectorKind, "VectorKind")
