"""SymPy's ``sympy.matrices.repmatrix``: the explicit matrices
(``RepMatrix``) and the mutable ones (``MutableRepMatrix``), whose shape
and entries live in Rust (a ``DenseRep``)."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.matrices.matrixbase import MatrixBase
from sympy_bela.matrices.utilities import _is_sequence

__all__ = ["MutableRepMatrix", "RepMatrix"]


class RepMatrix(MatrixBase):
    """An explicit matrix: the base of the dense and sparse, mutable and
    immutable matrix classes."""

    __slots__ = ()

    @property
    def _rep(self):
        from sympy_bela.core.numbers import Integer, Rational
        from sympy_bela.polys.domains import EXRAW, QQ, ZZ
        from sympy_bela.polys.matrices import DomainMatrix

        # Explicit matrices use sparse DomainMatrix representations in SymPy,
        # even if ordinary dense DomainMatrices use FLINT. Keep this projection
        # off the matrix arithmetic and indexing paths.
        storage = self._entry_storage()
        source = getattr(self, "_rep_source", None)
        if source is not None:
            rep, snapshot = source
            if snapshot is None or snapshot == (
                self.shape,
                storage.entry_domain,
                tuple(self._flat),
            ):
                return rep
        if storage is not None:
            domain = {"ZZ": ZZ, "QQ": QQ, "EXRAW": EXRAW}[storage.entry_domain]
            items = storage.todok()
        else:
            items = self.todok()
            domain = ZZ
            for entry in items.values():
                if not isinstance(entry, Rational):
                    domain = EXRAW
                    break
                if not isinstance(entry, Integer):
                    domain = QQ
        # The sparse constructor retains explicitly stored inexact zeros;
        # from_dok would discard them as domain zeros.
        rows = {}
        for (i, j), value in items.items():
            rows.setdefault(i, {})[j] = domain.from_sympy(value)
        return DomainMatrix(rows, self.shape, domain)

    @classmethod
    def _fromrep(cls, rep):
        matrix = cls._fromflat(*rep.shape, rep.to_sympy().to_list_flat())
        matrix._rep_source = (rep, None)
        return matrix


# The shared native operations (`bela_native`): `to_DM`.
_r._native_install(RepMatrix, "RepMatrix")


class MutableRepMatrix(RepMatrix):
    """An explicit matrix that can be changed in place."""

    __slots__ = ("_rep_source", "_storage")
    is_zero = False
    __hash__ = None

    def __new__(cls, *args, **kwargs):
        return cls._new(*args, **kwargs)

    @classmethod
    def _fromflat(cls, rows, cols, flat):
        obj = object.__new__(cls)
        obj._storage = _r.DenseRep(rows, cols, list(flat))
        return obj

    @property
    def rows(self):
        return self._storage.rows

    @property
    def cols(self):
        return self._storage.cols

    @property
    def _flat(self):
        return self._storage.flat()

    @classmethod
    def _fromrep(cls, rep):
        obj = object.__new__(cls)
        if isinstance(rep, _r.DenseRep):
            obj._storage = rep
        else:
            obj._storage = rep.to_Matrix()._storage
            # Preserve explicitly supplied domains and formats while the
            # representation still describes the native entries.
            obj._rep_source = (
                rep,
                (obj.shape, obj._storage.entry_domain, tuple(obj._flat)),
            )
        return obj

    def transpose(self):
        obj = object.__new__(type(self))
        obj._storage = self._storage.transpose()
        return obj

    def as_mutable(self):
        return type(self)._fromflat(self.rows, self.cols, self._flat)

    def _entry_storage(self):
        return self._storage

    def __setitem__(self, key, value):
        _r._mat_setitem(self, key, value)

    def copyin_list(self, key, value):
        if not _is_sequence(value):
            raise TypeError(f"`value` must be an ordered iterable, not {type(value)}.")
        return self.copyin_matrix(key, type(self)(value))

    def copyin_matrix(self, key, value):
        _r._mat_copyin_matrix(self, key, value)

    def row_op(self, i, f):
        for j in range(self.cols):
            self[i, j] = f(self[i, j], j)

    def col_op(self, j, f):
        for i in range(self.rows):
            self[i, j] = f(self[i, j], i)

    def zip_row_op(self, i, k, f):
        for j in range(self.cols):
            self[i, j] = f(self[i, j], self[k, j])

    def row_mult(self, i, factor):
        for j in range(self.cols):
            self[i, j] *= factor

    def row_add(self, s, t, k):
        for j in range(self.cols):
            self[t, j] += k * self[s, j]


_r._native_install(MutableRepMatrix, "MutableRepMatrix")
