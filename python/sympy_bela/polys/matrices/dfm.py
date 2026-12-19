"""``sympy.polys.matrices.dfm``: ``DFM`` under FLINT ground types, otherwise
the placeholder that supports no domain (as in SymPy)."""

from sympy_bela import _sympy_bela as _r

__all__ = ["DFM"]


class DFM_dummy:
    """Placeholder for the python-flint dense format."""


_r._native_install(DFM_dummy, "DFM_dummy")

if _r._ground_types() == "flint":
    from ._dfm import DFM
else:
    DFM = DFM_dummy
