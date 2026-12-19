"""The deprecated matrix mixins of ``sympy.matrices.common``.

SymPy 1.13 deprecated the mixin classes (``MatrixShaping``,
``MatrixArithmetic``, ...) that ``Matrix`` used to be assembled from.
Subclassing one, or testing ``isinstance`` against one, warns. Here every
mixin is a ``MutableRepMatrix`` whose methods are the explicit matrices'
(their logic is in Rust), so a class mixing ``_MinimalMatrix`` with a mixin
gets the full matrix API on its ``DenseRep``; results are built back
through the class's ``_new``.

The glue follows SymPy 1.14's ``sympy/matrices/common.py``, Copyright (c)
SymPy Development Team, BSD-3-Clause.
"""

from __future__ import annotations

from inspect import isfunction

from sympy_bela import _sympy_bela as _r
from sympy_bela.assumptions.refine import refine  # noqa: F401 - live source binding
from sympy_bela.core import S, sympify
from sympy_bela.matrices.exceptions import (  # noqa: F401
    MatrixError,
    NonInvertibleMatrixError,
    NonPositiveDefiniteMatrixError,
    NonSquareMatrixError,
    ShapeError,
)
from sympy_bela.matrices.repmatrix import MutableRepMatrix
from sympy_bela.matrices.utilities import a2idx, classof  # noqa: F401
from sympy_bela.utilities.exceptions import sympy_deprecation_warning

__all__ = [
    "MatrixArithmetic",
    "MatrixCommon",
    "MatrixOperations",
    "MatrixProperties",
    "MatrixRequired",
    "MatrixShaping",
    "MatrixSpecial",
]

_DEPRECATED_MIXINS = (
    "MatrixShaping",
    "MatrixSpecial",
    "MatrixProperties",
    "MatrixOperations",
    "MatrixArithmetic",
    "MatrixCommon",
    "MatrixDeterminant",
    "MatrixReductions",
    "MatrixSubspaces",
    "MatrixEigen",
    "MatrixCalculus",
    "MatrixDeprecated",
)


class _MatrixDeprecatedMeta(type):
    """``isinstance(M, MatrixCommon)`` still holds for every explicit
    matrix, with a deprecation warning."""

    def __instancecheck__(cls, instance):
        sympy_deprecation_warning(
            f"""
            Checking whether an object is an instance of {cls.__name__} is
            deprecated.

            Use `isinstance(obj, Matrix)` instead of `isinstance(obj, {cls.__name__})`.
            """,
            deprecated_since_version="1.13",
            active_deprecations_target="deprecated-matrix-mixins",
            stacklevel=3,
        )
        from sympy_bela.matrices.matrixbase import MatrixBase

        if cls.__name__ in _DEPRECATED_MIXINS + ("MatrixRequired",) and isinstance(
            instance, MatrixBase
        ):
            return True
        return super().__instancecheck__(instance)


class MatrixRequired(MutableRepMatrix, metaclass=_MatrixDeprecatedMeta):
    """Deprecated mixin class for making matrix classes."""

    def __init_subclass__(cls, **kwargs):
        # Only downstream subclasses warn, not the mixins themselves.
        if cls.__name__ not in _DEPRECATED_MIXINS:
            sympy_deprecation_warning(
                f"""
                Inheriting from the Matrix mixin classes is deprecated.

                The class {cls.__name__} is subclassing a deprecated mixin.
                """,
                deprecated_since_version="1.13",
                active_deprecations_target="deprecated-matrix-mixins",
                stacklevel=3,
            )
        super().__init_subclass__(**kwargs)

    @classmethod
    def _fromflat(cls, rows, cols, flat):
        return cls._new(rows, cols, list(flat))

    # Where the mixins differ from the explicit matrices' methods:

    def is_anti_symmetric(self, simplify=True):
        # Undecided entries count as nonzero.
        return MutableRepMatrix.is_anti_symmetric(self, simplify) is True


_r._native_install(MatrixRequired, "MatrixRequired")


class MatrixShaping(MatrixRequired):
    """Provides basic matrix shaping and extracting of submatrices"""


class MatrixSpecial(MatrixRequired):
    """Construction of special matrices"""


class MatrixProperties(MatrixRequired):
    """Provides basic properties of a matrix."""


class MatrixOperations(MatrixRequired):
    """Provides basic matrix shape and elementwise operations."""


class MatrixArithmetic(MatrixRequired):
    """Provides basic matrix arithmetic operations."""


# SymPy's mixins define the methods `MatrixBase` has: the same native
# operations, under SymPy's names there.
for _cls in (
    MatrixShaping,
    MatrixProperties,
    MatrixOperations,
    MatrixSpecial,
    MatrixArithmetic,
):
    _r._native_install(_cls, _cls.__name__)


class MatrixCommon(
    MatrixArithmetic, MatrixOperations, MatrixProperties, MatrixSpecial, MatrixShaping
):
    """All common matrix operations including basic arithmetic, shaping,
    and special matrices like `zeros`, and `eye`."""

    _diff_wrt = True


class _MinimalMatrix:
    """The minimum of a matrix-like object, for the deprecated mixins: the
    shape and the entries (kept in a ``DenseRep``)."""

    is_MatrixLike = True
    _sympify = staticmethod(sympify)
    _class_priority = 3
    zero = S.Zero
    one = S.One

    is_Matrix = True
    is_MatrixExpr = False
    _dm_rep = False

    def __new__(cls, *args, **kwargs):
        return object.__new__(cls)

    @classmethod
    def _new(cls, *args, **kwargs):
        return cls(*args, **kwargs)

    @classmethod
    def _fromflat(cls, rows, cols, flat):
        return cls(rows, cols, list(flat))

    def __init__(self, rows, cols=None, mat=None, copy=False):
        if isfunction(mat):
            mat = [mat(i, j) for i in range(rows) for j in range(cols)]
        if cols is None and mat is None:
            mat = rows
        rows, cols = getattr(mat, "shape", (rows, cols))
        try:
            # A list of rows sets the shape.
            cols = len(mat[0])
            rows = len(mat)
            mat = [x for row in mat for x in row]
        except (IndexError, TypeError):
            pass
        if rows is None or cols is None:
            raise NotImplementedError("Cannot initialize matrix with given parameters")
        self._storage = _r.DenseRep(rows, cols, [self._sympify(x) for x in mat])

    @property
    def rows(self):
        return self._storage.rows

    @property
    def cols(self):
        return self._storage.cols

    @property
    def mat(self):
        return tuple(self._storage.flat())

    @property
    def _flat(self):
        return self._storage.flat()

    @property
    def shape(self):
        return (self.rows, self.cols)

    def __getitem__(self, key):
        if isinstance(key, slice):
            return self.mat[key]
        return _r._mat_getitem_key(self, key)

    def __iter__(self):
        return iter(self._storage.flat())

    def __eq__(self, other):
        try:
            classof(self, other)
        except TypeError:
            return False
        return self.shape == other.shape and list(self) == list(other)

    __hash__ = None

    def __len__(self):
        return self.rows * self.cols

    def __repr__(self):
        return f"_MinimalMatrix({self.rows}, {self.cols}, {self.mat})"

    __str__ = __repr__


class _CastableMatrix:  # this is needed here ONLY FOR TESTS.
    def as_mutable(self):
        return self

    def as_immutable(self):
        return self


class _MatrixWrapper:
    """A matrix-like view of another library's matrix (NumPy, mpmath):
    ``.rows``, ``.cols``, ``.shape``, indexing and iteration."""

    is_Matrix = False  # needs to be here because of __getattr__
    is_MatrixLike = True

    def __init__(self, mat, shape):
        self.mat = mat
        self.shape = shape
        self.rows, self.cols = shape

    def __getitem__(self, key):
        if isinstance(key, tuple):
            return sympify(self.mat.__getitem__(key))
        return sympify(self.mat.__getitem__((key // self.rows, key % self.cols)))

    def __iter__(self):  # supports numpy.matrix and numpy.array
        mat = self.mat
        cols = self.cols
        return iter(sympify(mat[r, c]) for r in range(self.rows) for c in range(cols))


def _matrixify(mat):
    """A matrix or matrix-like ``mat`` as it is, a 2-D array (NumPy,
    mpmath) wrapped in a ``_MatrixWrapper``, anything else unchanged."""
    if getattr(mat, "is_Matrix", False) or getattr(mat, "is_MatrixLike", False):
        return mat
    if not (getattr(mat, "is_Matrix", True) or getattr(mat, "is_MatrixLike", True)):
        return mat
    shape = None
    if hasattr(mat, "shape"):  # numpy, scipy.sparse
        if len(mat.shape) == 2:
            shape = mat.shape
    elif hasattr(mat, "rows") and hasattr(mat, "cols"):  # mpmath
        shape = (mat.rows, mat.cols)
    if shape:
        return _MatrixWrapper(mat, shape)
    return mat
