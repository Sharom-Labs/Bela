"""``BaseScalar``, the coordinate variables of a coordinate system."""

from sympy_bela.core import AtomicExpr
from sympy_bela.kind import NumberKind

from ._glue import _r, bind

__all__ = ["BaseScalar"]


class BaseScalar(AtomicExpr):
    """A coordinate variable of a ``CoordSys3D``: ``C.x`` is
    ``BaseScalar(0, C)``. Users don't normally make them."""

    __slots__ = ()
    is_commutative = True
    kind = NumberKind
    is_symbol = True
    _diff_wrt = True

    def __new__(cls, index, system, pretty_str=None, latex_str=None):
        return _r._vec_new("BaseScalar", index, system)

    def _latex(self, printer=None):
        return self._latex_form


bind(BaseScalar, props="system _system _id _name _pretty_form _latex_form precedence")
BaseScalar.name = BaseScalar._name
_r._register_more({"BaseScalar": BaseScalar})
