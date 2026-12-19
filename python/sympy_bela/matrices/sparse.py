"""Sparse explicit result shell using the existing native explicit storage.

Fraction-free decomposition returns sparse P/L/D factors, as SymPy does.
Storage remains DenseRep, but sparse matrices are not dense-matrix subtypes.
This is not a new sparse storage engine or a complete sparse API.
"""

from sympy_bela import _sympy_bela as _r
from sympy_bela.matrices.repmatrix import MutableRepMatrix, RepMatrix


class SparseRepMatrix(RepMatrix):
    """An explicit matrix stored sparsely (by bela, densely). The
    decompositions and triangular solves follow the nonzero structure, as
    SymPy's sparse versions do (their entries differ from the dense ones)."""

    __slots__ = ()

    def adjoint(self):
        return self._fromrs(_r._mat_struct1("adjoint_sparse", self._rs(), 0))

    def as_immutable(self):
        from sympy_bela.matrices.immutable import ImmutableSparseMatrix

        if isinstance(self, ImmutableSparseMatrix):
            return self
        # Sparse conversion reconstructs its domain but preserves stored order.
        result = ImmutableSparseMatrix._fromflat(self.rows, self.cols, self._flat)
        storage = self._entry_storage()
        if storage is not None:
            result._entry_state = storage.reclassified()
        return result

    def as_mutable(self):
        return MutableSparseMatrix._fromflat(self.rows, self.cols, self._flat)

    @property
    def _smat(self):
        from sympy_bela.utilities.exceptions import sympy_deprecation_warning

        sympy_deprecation_warning(
            """
            The private _smat attribute of SparseMatrix is deprecated. Use the
            .todok() method instead.
            """,
            deprecated_since_version="1.9",
            active_deprecations_target="deprecated-private-matrix-attributes",
        )
        return self.todok()

    @property
    def CL(self):
        return self.col_list()

    @property
    def RL(self):
        return self.row_list()


_r._native_install(SparseRepMatrix, "SparseRepMatrix")
# The source inherits the original MatrixBase static alias.
del SparseRepMatrix._sympify


class MutableSparseMatrix(SparseRepMatrix, MutableRepMatrix):
    """``SparseMatrix``: a mutable sparse matrix."""

    # No __slots__: instances take attributes, as SymPy's do.
    _class_priority = 3


SparseMatrix = MutableSparseMatrix
