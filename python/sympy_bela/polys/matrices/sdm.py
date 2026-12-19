"""SymPy's ``SDM`` (``sympy.polys.matrices.sdm``): a sparse matrix as a dict
of row dicts; the methods are Rust (``sympy_bela._sympy_bela.polys.matrices.sdm``)."""

from sympy_bela._sympy_bela.polys.matrices import sdm as _sdm
from sympy_bela._sympy_bela.polys.matrices.sdm import sdm_irref, sdm_rref_den

from ._bind import bind

__all__ = ["SDM", "sdm_irref", "sdm_rref_den"]


class SDM(dict):
    """A sparse matrix of domain elements: ``SDM(elemsdict, shape, domain)``."""

    fmt = "sparse"
    is_DFM = False
    is_DDM = False

    def to_dfm(self):
        return self.to_ddm().to_dfm()


bind(
    SDM,
    _sdm,
    methods=(
        "__add__",
        "__sub__",
        "__neg__",
        "__mul__",
        "__rmul__",
    ),
    classmethods=(),
)
SDM.__hash__ = None

from sympy_bela import _sympy_bela as _r

_r._native_install(SDM, "SDM")


# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

sdm_transpose = _r._native_function("sdm_transpose", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
unop_dict = _r._native_function("unop_dict", _sys.modules[__name__])
