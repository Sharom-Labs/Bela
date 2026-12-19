"""``MatrixKind`` (``sympy.matrices.kind``)."""

from sympy_bela.core import Mul
from sympy_bela.kind import Kind, NumberKind, _NumberKind

__all__ = ["MatrixKind"]


class MatrixKind(Kind):
    """The kind of matrices, with the kind of their elements
    (``NumberKind`` by default)."""

    def __new__(cls, element_kind=NumberKind):
        obj = super().__new__(cls, element_kind)
        obj.element_kind = element_kind
        return obj

    def __repr__(self):
        return f"MatrixKind({self.element_kind})"


@Mul._kind_dispatcher.register(_NumberKind, MatrixKind)
def num_mat_mul(k1, k2):
    """A number times a matrix is a matrix of the elements' product kind."""
    if not isinstance(k2, MatrixKind):
        k1, k2 = k2, k1
    return MatrixKind(Mul._kind_dispatcher(k1, k2.element_kind))


@Mul._kind_dispatcher.register(MatrixKind, MatrixKind)
def mat_mat_mul(k1, k2):
    """A matrix times a matrix is a matrix of the elements' product kind."""
    return MatrixKind(Mul._kind_dispatcher(k1.element_kind, k2.element_kind))
