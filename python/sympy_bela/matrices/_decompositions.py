"""The ``MatrixBase`` decompositions (``sympy/matrices/decompositions.py``):
Cholesky, LDL, LU, QR, rank and the solves built on them; in Rust
(``bela_matrix``), these methods convert the arguments and results.

The glue follows SymPy 1.14's ``sympy/matrices``, Copyright (c) SymPy
Development Team, BSD-3-Clause.
"""

from __future__ import annotations

from sympy_bela import _sympy_bela as _r
from sympy_bela.matrices.utilities import _iszero


class _MatrixDecompositions:
    """Mixed into ``MatrixBase``."""

    __slots__ = ()

    def _QRdecomposition_optional(self, normalize=True):
        from sympy_bela.matrices.sparse import SparseRepMatrix

        Q, R = _r._mat_qr(self._rs(), normalize, isinstance(self, SparseRepMatrix))
        return self.__class__._fromrs(Q), self.__class__._fromrs(R)

    @property
    def is_positive_definite(self):
        return _r._mat_definite(self._rs(), "is_positive_definite")

    @property
    def is_positive_semidefinite(self):
        return _r._mat_definite(self._rs(), "is_positive_semidefinite")

    @property
    def is_negative_definite(self):
        return _r._mat_definite(self._rs(), "is_negative_definite")

    @property
    def is_negative_semidefinite(self):
        return _r._mat_definite(self._rs(), "is_negative_semidefinite")

    @property
    def is_indefinite(self):
        return _r._mat_definite(self._rs(), "is_indefinite")

    def _verify_invertible(self, iszerofunc=_iszero):
        return _r._mat_verify_invertible(self._rs(), iszerofunc)
