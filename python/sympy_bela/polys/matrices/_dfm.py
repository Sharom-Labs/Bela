"""SymPy's ``DFM`` (``sympy.polys.matrices._dfm``): the dense format of
``DomainMatrix`` over ``ZZ``, ``QQ`` and prime ``GF(p)`` under FLINT ground
types. SymPy wraps a python-flint matrix; here the rows are kept as in a
``DDM`` and the methods are Rust (the engine's exact dense algorithms), so
python-flint is not needed."""

from sympy_bela import _sympy_bela as _r
from sympy_bela.external.importtools import import_module

__all__ = ["DFM"]

# SymPy's module global: ``DFM._get_flint_func`` returns its matrix classes.
flint = import_module("flint")


class DFM(list):
    """A dense matrix over ``ZZ``, ``QQ`` or ``GF(p)``:
    ``DFM(rowslist, shape, domain)``."""

    fmt = "dense"
    is_DFM = True
    is_DDM = False
    __hash__ = None

    @property
    def rep(self):
        """The matrix SymPy wraps (a python-flint one there): here the rows
        themselves, which also read ``rep[i, j]``."""
        return self


_r._native_install(DFM, "DFM")
