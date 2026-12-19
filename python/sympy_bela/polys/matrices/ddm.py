"""SymPy's ``DDM`` (``sympy.polys.matrices.ddm``): a dense matrix as a list
of row lists; the methods are Rust (``sympy_bela._sympy_bela.polys.matrices.ddm``)."""

from sympy_bela._sympy_bela.polys.matrices import ddm as _ddm

from ._bind import bind
from .dfm import DFM

__all__ = ["DDM"]


class DDM(list):
    """A dense matrix of domain elements: ``DDM(rowslist, shape, domain)``."""

    fmt = "dense"
    is_DFM = False
    is_DDM = True

    def to_dfm(self):
        return DFM(list(self), self.shape, self.domain)


bind(
    DDM,
    _ddm,
    methods=(
        "__add__",
        "__sub__",
        "__neg__",
        "__mul__",
        "__rmul__",
        "__matmul__",
    ),
    classmethods=(),
)
DDM.__hash__ = None

from .sdm import SDM

__all__ += ["SDM"]

from sympy_bela import _sympy_bela as _r

_r._native_install(DDM, "DDM")

# Structural builtin used by the shared flat iterator (also a live module binding).
from itertools import chain  # noqa: F401
