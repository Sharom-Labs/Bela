"""``ImmutableDenseMatrix`` (``ImmutableMatrix``), an explicit matrix that
is an expression (``sympy.matrices.immutable``).

An instance is the native node ``ImmutableDenseMatrix(rows, cols,
Tuple(*entries))``; the methods it shares with ``Matrix`` are
``MatrixBase``'s.
"""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.core.sympify import _sympify, _sympy_converter
from sympy_bela.matrices.dense import DenseMatrix
from sympy_bela.matrices.expressions.matexpr import MatrixExpr
from sympy_bela.matrices.matrixbase import MatrixBase
from sympy_bela.matrices.repmatrix import RepMatrix
from sympy_bela.matrices.sparse import SparseRepMatrix
from sympy_bela.matrices.utilities import _stored

__all__ = [
    "ImmutableDenseMatrix",
    "ImmutableMatrix",
    "ImmutableRepMatrix",
    "ImmutableSparseMatrix",
]


class ImmutableRepMatrix(RepMatrix, MatrixExpr):
    """An explicit matrix that is an expression (and so immutable)."""

    __slots__ = ("__dict__",)

    def _entry_storage(self):
        return self.__dict__.get("_entry_state")


_r._native_install(ImmutableRepMatrix, "ImmutableRepMatrix")


class ImmutableDenseMatrix(DenseMatrix, ImmutableRepMatrix):
    """An immutable, hashable dense matrix; an expression."""

    __slots__ = ()

    # MatrixExpr is not iterable; an explicit matrix is.
    _iterable = True
    _class_priority = 8
    _op_priority = 10.001

    __hash__ = _r.Base.__hash__
    __eq__ = MatrixBase.__eq__
    __ne__ = MatrixBase.__ne__

    def __new__(cls, *args, **kwargs):
        return cls._new(*args, **kwargs)

    @classmethod
    def _new(cls, *args, **kwargs):
        if len(args) == 1 and isinstance(args[0], ImmutableDenseMatrix):
            return args[0]
        return MatrixBase._new.__func__(cls, *args, **kwargs)

    @classmethod
    def _fromflat(cls, rows, cols, flat):
        m = _r._imm_new(rows, cols, list(flat))
        # Explicit construction owns a fresh view, even for the canonical class.
        # Only the one-immutable-argument shortcut in _new returns its input.
        return _r._mat_as_class(cls, m)

    @property
    def rows(self):
        return int(self.args[0])

    @property
    def cols(self):
        return int(self.args[1])

    @property
    def shape(self):
        return (self.rows, self.cols)

    @property
    def _flat(self):
        return tuple(_r._imm_flat(self))

    def _entry(self, i, j, **kwargs):
        return self[i, j]

    def __setitem__(self, *args):
        raise TypeError(f"Cannot set values of {self.__class__}")


ImmutableMatrix = ImmutableDenseMatrix


class ImmutableSparseMatrix(SparseRepMatrix, ImmutableRepMatrix):
    """An immutable, hashable sparse matrix; an expression whose arguments
    are ``(rows, cols, Dict({(i, j): v}))`` with the nonzero entries."""

    __slots__ = ()

    is_Matrix = True
    _iterable = True
    _class_priority = 9
    _op_priority = 10.001

    __hash__ = _r.Base.__hash__
    __eq__ = MatrixBase.__eq__
    __ne__ = MatrixBase.__ne__

    def __new__(cls, *args, **kwargs):
        return cls._new(*args, **kwargs)

    @classmethod
    def _new(cls, *args, **kwargs):
        return MatrixBase._new.__func__(cls, *args, **kwargs)

    @classmethod
    def _fromflat(cls, rows, cols, flat):
        from sympy_bela.containers import Dict
        from sympy_bela.core import Integer

        c = cols
        smat = {divmod(k, c): v for k, v in enumerate(flat) if _stored(v)}
        m = _r._mat_new(
            "ImmutableSparseMatrix", [Integer(rows), Integer(cols), Dict(smat)]
        )
        return _r._mat_as_class(cls, m)

    rows = ImmutableDenseMatrix.rows
    cols = ImmutableDenseMatrix.cols
    shape = ImmutableDenseMatrix.shape
    _flat = ImmutableDenseMatrix._flat
    copy = ImmutableDenseMatrix.copy
    as_immutable = ImmutableDenseMatrix.as_immutable
    _entry = ImmutableDenseMatrix._entry

    def __setitem__(self, *args):
        raise TypeError(f"Cannot set values of {self.__class__}")


_r._register_more(
    {
        "ImmutableDenseMatrix": ImmutableDenseMatrix,
        "ImmutableSparseMatrix": ImmutableSparseMatrix,
    }
)


def _init_dict():
    from sympy_bela.containers import Dict

    _r._mat_init_dict(Dict)


_init_dict()


def _register_mpmath_matrix():
    """``sympify`` of an mpmath matrix (registered once mpmath is in use)."""
    import mpmath

    def from_mpmath_matrix(m):
        return ImmutableDenseMatrix(m.rows, m.cols, [_sympify(x) for x in m])

    _sympy_converter[mpmath.matrix] = from_mpmath_matrix


_sympy_converter[MatrixBase] = lambda m: m.as_immutable()
