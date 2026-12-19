"""SymPy's ``sympy.matrices.determinant`` helpers: the pivot searches of
the eliminations (in Rust, ``bela_matrix::det``)."""

from __future__ import annotations

from sympy_bela import _sympy_bela as _r
from sympy_bela.matrices.exceptions import NonSquareMatrixError
from sympy_bela.matrices.utilities import _iszero


def _find_reasonable_pivot_naive(col, iszerofunc=_iszero, simpfunc=None):
    """The first entry of ``col`` known to be nonzero, else the first
    undecided one: ``(offset, value, assumed_nonzero, newly_determined)``,
    simplifying the undecided entries with ``simpfunc`` if given."""
    return _r._find_reasonable_pivot_naive(list(col), iszerofunc, simpfunc)


def _det_laplace(M):
    """The determinant by Laplace (cofactor) expansion."""
    if not M.is_square:
        raise NonSquareMatrixError()
    if M.shape[0] == 0:
        return M.one
    return M._eval_det_laplace()


def _det_bird(M):
    """The determinant by Bird's division-free algorithm."""
    if M.shape[0] == 0:
        return M.one
    return M._eval_det_bird()
