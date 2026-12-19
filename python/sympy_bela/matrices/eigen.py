"""SymPy's ``sympy.matrices.eigen`` helpers (in Rust,
``bela_matrix::definite``)."""

from __future__ import annotations

from sympy_bela import _sympy_bela as _r


def _is_positive_semidefinite_cholesky(M):
    """Whether ``M`` (Hermitian) is positive semidefinite, by the pivoted
    Cholesky factorization."""
    return _r._mat_definite(M._rs(), "_is_positive_semidefinite_cholesky")


eigenvals_error_message = (
    "It is not always possible to express the eigenvalues of a matrix "
    + "of size 5x5 or higher in radicals. "
    + "We have CRootOf, but domains other than the rationals are not "
    + "currently supported. "
    + "If there are no symbols in the matrix, "
    + "it should still be possible to compute numeric approximations "
    + "of the eigenvalues using "
    + "M.evalf().eigenvals() or M.charpoly().nroots()."
)
