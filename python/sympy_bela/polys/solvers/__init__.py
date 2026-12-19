"""SymPy's ``sympy.polys.solvers``: linear systems of ring elements; the
algorithms run in Rust (``sympy_bela._sympy_bela.polys.solvers``)."""

__all__ = ["PolyNonlinearError", "eqs_to_matrix", "solve_lin_sys", "sympy_eqs_to_ring"]

from sympy_bela.matrices.dense import MutableDenseMatrix


class PolyNonlinearError(Exception):
    """Raised by ``solve_lin_sys`` for nonlinear equations."""


class RawMatrix(MutableDenseMatrix):
    """A matrix of ring elements and its ``ring`` (deprecated since 1.9: use
    ``DomainMatrix`` or ``Matrix``). The entries are expressions (native
    matrices hold no raw Python objects), as ``__init__`` leaves them in
    SymPy."""

    def __init__(self, *args, **kwargs):
        _raw_matrix_init(self)


from sympy_bela._sympy_bela.polys.solvers import (
    _raw_matrix_init,
    eqs_to_matrix,
    solve_lin_sys,
    sympy_eqs_to_ring,
)
