"""SymPy's ``DomainMatrix`` (``sympy.polys.matrices.domainmatrix``): a matrix
over a domain with a ``DDM`` or ``SDM`` representation; the methods are
Rust (``sympy_bela._sympy_bela.polys.matrices.domainmatrix``)."""

from functools import reduce  # noqa: F401 - live unification helper binding

from sympy_bela import _sympy_bela as _r
from sympy_bela._sympy_bela.polys.matrices import _register_matrix_classes
from sympy_bela._sympy_bela.polys.matrices import domainmatrix as _dm
from sympy_bela._sympy_bela.polys.matrices.domainmatrix import DM

from ._bind import bind
from .ddm import DDM
from .dfm import DFM
from .domainscalar import DomainScalar
from .sdm import SDM

__all__ = ["DDM", "DFM", "DM", "SDM", "DomainMatrix", "DomainScalar"]


class DomainMatrix:
    """A matrix over a domain: ``DomainMatrix(rows, shape, domain, *, fmt=None)``
    with ``rows`` a list of lists or a dict of dicts."""

    __slots__ = ("domain", "rep", "shape")
    __hash__ = None


bind(
    DomainMatrix,
    _dm,
    methods=(
        "__reduce__",
        "__getitem__",
        "__setitem__",
        "to_dfm",
        "__mul__",
        "__rmul__",
        "__truediv__",
        "__eq__",
        "_solve",
    ),
    properties=("is_zero_matrix", "is_upper", "is_lower", "is_diagonal", "is_square"),
)

_r._native_install(DomainMatrix, "DomainMatrix")
_register_matrix_classes(DDM, SDM, DomainMatrix)
