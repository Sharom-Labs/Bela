"""``MatrixBase``, the methods shared by the explicit matrix classes
(``sympy.matrices.matrixbase``, ``repmatrix``).

The arithmetic and the linear algebra are in Rust (``bela_matrix``);
the methods here handle the Python protocols and dispatch.
The glue follows SymPy 1.14's ``sympy/matrices``, Copyright (c) SymPy
Development Team, BSD-3-Clause.
"""

from __future__ import annotations

from sympy_bela import _sympy_bela as _r
from sympy_bela._print_helpers import Printable
from sympy_bela.assumptions.refine import refine  # noqa: F401 - live source binding
from sympy_bela.core import (
    Basic,
    Expr,
    S,
    Symbol,
    sympify,
)
from sympy_bela.core.basic import (
    _constructor_postprocessor_mapping,
    _exec_constructor_postprocessors,
    _postprocessed,
)
from sympy_bela.core.sympify import _sympify
from sympy_bela.functions.elementary.complexes import Abs
from sympy_bela.matrices._aliases import _MatrixAliases
from sympy_bela.matrices._analytic import _MatrixAnalytic
from sympy_bela.matrices._decompositions import _MatrixDecompositions
from sympy_bela.matrices.exceptions import (
    NonInvertibleMatrixError,  # noqa: F401 - SymPy's matrixbase exports this name
    NonSquareMatrixError,
    ShapeError,
)
from sympy_bela.matrices.kind import MatrixKind
from sympy_bela.matrices.utilities import (
    _coerce_operand,
    _defer_to_matexpr,
    _iszero,
    _unify_with_other,
    a2idx,  # noqa: F401 - SymPy's matrixbase has it
)
from sympy_bela.utilities.iterables import NotIterable

__all__ = ["DeferredVector", "MatrixBase"]

# Set by sympy_bela.matrices once the classes exist (they subclass MatrixBase).
Matrix = MutableDenseMatrix = ImmutableDenseMatrix = None
diag = zeros = srepr = None


class MatrixBase(_MatrixAliases, _MatrixAnalytic, _MatrixDecompositions, Printable):
    """The shared base of the dense matrix classes, as SymPy's
    ``MatrixBase`` and ``RepMatrix``."""

    __slots__ = ()

    is_Matrix = True
    is_MatrixExpr = False
    is_number = False
    _diff_wrt = True
    _op_priority = 10.01

    @property
    def kind(self):
        return MatrixKind(_r._mat_element_kind(self.flat()))

    _class_priority = 3
    # Whether SymPy keeps the class's entries in a DomainMatrix (``_rep``),
    # which some methods convert results through.
    _dm_rep = True
    _sympify = staticmethod(sympify)
    _sage_ = Basic._sage_
    zero = S.Zero
    one = S.One

    # -- construction ----------------------------------------------------------

    @classmethod
    def _handle_creation_inputs(cls, *args, **kwargs):
        """Return the number of rows, cols and flat matrix elements."""
        return _r._mat_creation_inputs(cls, args, kwargs.get("evaluate", True))

    @classmethod
    def _new(cls, *args, copy=True, **kwargs):
        if copy is False:
            if len(args) != 3:
                raise TypeError(
                    "'copy=False' requires a matrix be initialized as rows,cols,[list]"
                )
            rows, cols, flat_list = args
        else:
            rows, cols, flat_list = cls._handle_creation_inputs(*args, **kwargs)
            flat_list = list(flat_list)
        for e in flat_list:
            if not isinstance(e, Expr):
                if not isinstance(e, (Basic, list, MatrixBase)):
                    raise NotImplementedError(
                        f"non-Expr objects in a Matrix: {type(e).__name__}"
                    )
                _non_expr_warning()
                break
        return _mat_capture_key_layout(cls._fromflat(rows, cols, flat_list), args)

    @classmethod
    def _fromflat(cls, rows, cols, flat):
        raise NotImplementedError

    @classmethod
    def _fromrs(cls, t):
        rows, cols, flat = t
        return cls._fromflat(rows, cols, flat)

    def _rs(self):
        return (self.rows, self.cols, self._flat)

    # -- shape and access ------------------------------------------------------

    @property
    def shape(self):
        return (self.rows, self.cols)

    @property
    def func(self):
        return type(self)

    def __len__(self):
        return self.rows * self.cols

    def __array__(self, dtype=object, copy=None):
        if copy is not None and not copy:
            raise TypeError(
                "Cannot implement copy=False when converting Matrix to ndarray"
            )
        import numpy as np

        a = np.empty(self.shape, dtype)
        for i in range(self.rows):
            for j in range(self.cols):
                a[i, j] = self[i, j]
        return a

    def __iter__(self):
        if type(self).__getitem__ is not MatrixBase.__getitem__:
            # SymPy's sequence iterator sees subclass indexing overrides.
            return self._iter_by_index()
        return iter(list(self._flat))

    def _iter_by_index(self):
        index = 0
        while True:
            try:
                entry = self[index]
            except (IndexError, StopIteration):
                return
            yield entry
            index += 1

    @classmethod
    def from_dok(cls, rows, cols, dok):
        """The ``rows x cols`` matrix with the entries of the dict ``dok``."""
        dok = {ij: cls._sympify(v) for ij, v in dok.items()}
        return cls._new(rows, cols, lambda i, j: dok.get((i, j), cls.zero))

    def _entry_storage(self):
        return None

    def iter_values(self):
        storage = self._entry_storage()
        kind, source = (
            storage.iter_values()
            if storage is not None
            else _r._mat_nonzero_view(self._rs())
        )
        if kind == "map":
            # The map-versus-generator type is observable in SymPy.
            return map(lambda value: value, source)  # noqa: C417
        return (value for value in source)

    def __getitem__(self, key):
        return _r._mat_getitem_key(self, key)

    def as_mutable(self):
        return MutableDenseMatrix(self)

    def as_immutable(self):
        result = ImmutableDenseMatrix._fromflat(self.rows, self.cols, list(self._flat))
        storage = self._entry_storage()
        if storage is not None:
            result._entry_state = storage.copy()
        return result

    def as_explicit(self):
        return self

    # -- printing --------------------------------------------------------------

    def table(
        self,
        printer=None,
        rowstart="[",
        rowend="]",
        rowsep="\n",
        colsep=", ",
        align="right",
    ):
        if 0 in self.shape:
            return "[]"
        res = []
        maxlen = [0] * self.cols
        for i in range(self.rows):
            res.append([])
            for j in range(self.cols):
                e = self[i, j]
                s = printer._print(e) if printer else _r.str_with(e, 1, None)
                res[-1].append(s)
                maxlen[j] = max(len(s), maxlen[j])
        align = {
            "left": "ljust",
            "right": "rjust",
            "center": "center",
            "<": "ljust",
            ">": "rjust",
            "^": "center",
        }[align]
        for i, row in enumerate(res):
            for j, elem in enumerate(row):
                row[j] = getattr(elem, align)(maxlen[j])
            res[i] = rowstart + colsep.join(row) + rowend
        return rowsep.join(res)

    def _format_str(self, printer=None):
        if 0 in self.shape:
            return f"Matrix({self.rows}, {self.cols}, [])"
        table = self.table(printer, rowsep=",\n")
        if self.rows == 1:
            return f"Matrix([{table}])"
        return f"Matrix([\n{table}])"

    def __str__(self):
        if 0 in self.shape:
            return f"Matrix({self.rows}, {self.cols}, [])"
        return f"Matrix({self.tolist()})"

    def __repr__(self):
        return self._format_str()

    def _srepr(self):
        name = type(self).__name__
        if (self.rows == 0) ^ (self.cols == 0):
            return f"{name}({self.rows}, {self.cols}, [])"
        rows = ", ".join(
            "[" + ", ".join(srepr(e) for e in r) + "]" for r in self.tolist()
        )
        return f"{name}([{rows}])"

    @property
    def _sympy_(self):
        from sympy_bela._sympy import conversion

        return conversion(self)

    # -- comparison ------------------------------------------------------------

    def __eq__(self, other):
        if not isinstance(other, (MatrixBase, Basic)) and hasattr(other, "_sympy_"):
            other = other._sympy_()
        if not isinstance(other, MatrixBase):
            return NotImplemented
        return self.shape == other.shape and list(self._flat) == list(other._flat)

    def __ne__(self, other):
        r = self.__eq__(other)
        return r if r is NotImplemented else not r

    # -- arithmetic ------------------------------------------------------------

    def __add__(self, other):
        other, T = _coerce_operand(self, other)
        if T != "is_matrix":
            return NotImplemented
        if self.shape != other.shape:
            raise ShapeError(f"Matrix size mismatch: {self.shape} + {other.shape}.")
        if type(self) is MutableDenseMatrix is type(other):
            left, right = self._storage, other._storage
            if type(left) is _r.DenseRep is type(right):
                result = _r._mat_add(self, other)
                if result is not None:
                    return result
        a, b = self, other
        if a.__class__ != classof(a, b):
            b, a = a, b
        return classof(a, b)._fromrs(_r._mat_add(a._rs(), b._rs()))

    def __radd__(self, other):
        return self.__add__(other)

    def __sub__(self, a):
        return self + (-a)

    def __rsub__(self, a):
        return (-self) + a

    def __neg__(self):
        return self._eval_scalar_mul(-1)

    def _eval_scalar_mul(self, other):
        other = _sympify(other)
        return self._fromrs(_r._mat_scalar_mul(self._rs(), other, False))

    def _eval_scalar_rmul(self, other):
        other = _sympify(other)
        return self._fromrs(_r._mat_scalar_mul(self._rs(), other, True))

    def __mul__(self, other):
        return self.multiply(other)

    def multiply(self, other, dotprodsimp=None):
        a, b, T = _unify_with_other(self, other)
        if T == "possible_scalar":
            try:
                return a._eval_scalar_mul(b)
            except TypeError:
                return NotImplemented
        if T == "is_matrix":
            if a.shape[1] != b.shape[0]:
                raise ShapeError(f"Matrix size mismatch: {a.shape} * {b.shape}.")
            out = a._fromrs(_r._mat_mul(a._rs(), b._rs(), dotprodsimp))
            if _constructor_postprocessor_mapping and _postprocessed(
                a.flat() + b.flat()
            ):
                # Entries such as vectors whose sums are of their own class.
                out = out.applyfunc(_exec_constructor_postprocessors)
            return out
        return NotImplemented

    def __rmul__(self, other):
        return self.rmultiply(other)

    def rmultiply(self, other, dotprodsimp=None):
        a, b, T = _unify_with_other(self, other)
        if T == "possible_scalar":
            try:
                return a._eval_scalar_rmul(b)
            except TypeError:
                return NotImplemented
        if T == "is_matrix":
            if a.shape[0] != b.shape[1]:
                raise ShapeError("Matrix size mismatch.")
            return b.multiply(a, dotprodsimp=dotprodsimp)
        return NotImplemented

    def __matmul__(self, other):
        a, b, T = _unify_with_other(self, other)
        if T != "is_matrix":
            return NotImplemented
        return a.__mul__(b)

    def __rmatmul__(self, other):
        a, b, T = _unify_with_other(self, other)
        if T != "is_matrix":
            return NotImplemented
        return a.__rmul__(b)

    def __truediv__(self, other):
        return self * (self.one / other)

    def __pow__(self, exp):
        return self.pow(exp)

    def __abs__(self):
        return self._new(self.rows, self.cols, lambda i, j: Abs(self[i, j]))

    def __mod__(self, other):
        return self.applyfunc(lambda x: x % other)

    # -- elementwise operations ------------------------------------------------

    def _eval_trigsimp(self, **opts):
        from sympy_bela._sympy_bela.simplify import trigsimp

        if not opts:
            # The table function itself: its entries may run in parallel.
            return self.applyfunc(trigsimp)
        return self.applyfunc(lambda x: trigsimp(x, **opts))

    @property
    def C(self):
        return self.conjugate()

    @property
    def T(self):
        return self.transpose()

    @property
    def H(self):
        return self.adjoint()

    def _eval_derivative(self, arg):
        return self.applyfunc(lambda x: x.diff(arg))

    # -- queries ---------------------------------------------------------------

    @property
    def free_symbols(self):
        return set().union(*(i.free_symbols for i in set(self.values())))

    @property
    def is_square(self):
        return self.rows == self.cols

    @property
    def is_zero_matrix(self):
        return _r._mat_structure(self._rs(), "is_zero_matrix")

    @property
    def is_upper(self):
        return _r._mat_structure(self._rs(), "is_upper")

    @property
    def is_lower(self):
        return _r._mat_structure(self._rs(), "is_lower")

    @property
    def is_Identity(self):
        return bool(
            _r._mat_is_identity(
                ImmutableDenseMatrix._fromflat(self.rows, self.cols, self._flat)
            )
        )

    # -- structure -------------------------------------------------------------

    def _eval_row_join(self, other):
        return self._fromrs(_r._mat_struct2("row_join", self._rs(), other._rs()))

    def _eval_col_join(self, other):
        return self._fromrs(_r._mat_struct2("col_join", self._rs(), other._rs()))

    def _eval_row_insert(self, pos, other):
        return self.row_insert(pos, other)

    def _eval_col_insert(self, pos, other):
        return self.col_insert(pos, other)

    # -- vectors ---------------------------------------------------------------

    # -- linear algebra --------------------------------------------------------

    # -- more queries and structure ------------------------------------------

    @property
    def is_echelon(self):
        return self._is_echelon(_iszero)

    def _is_echelon(self, iszerofunc):
        if iszerofunc is _iszero:
            return _r._mat_structure(self._rs(), "is_echelon")
        M = self
        if M.rows <= 0 or M.cols <= 0:
            return True
        zeros_below = all(iszerofunc(t) for t in M[1:, 0])
        if iszerofunc(M[0, 0]):
            return zeros_below and M[:, 1:]._is_echelon(iszerofunc)
        return zeros_below and M[1:, 1:]._is_echelon(iszerofunc)

    @property
    def is_hermitian(self):
        return _r._mat_structure(self._rs(), "is_hermitian")

    @property
    def is_upper_hessenberg(self):
        return _r._mat_structure(self._rs(), "is_upper_hessenberg")

    @property
    def is_lower_hessenberg(self):
        return _r._mat_structure(self._rs(), "is_lower_hessenberg")

    @property
    def is_weakly_diagonally_dominant(self):
        return self._diagonally_dominant("is_nonnegative")

    @property
    def is_strongly_diagonally_dominant(self):
        return self._diagonally_dominant("is_positive")

    def _diagonally_dominant(self, fact):
        name = {
            "is_nonnegative": "is_weakly_diagonally_dominant",
            "is_positive": "is_strongly_diagonally_dominant",
        }[fact]
        return _r._mat_structure(self._rs(), name)

    # -- elementary operations -------------------------------------------------

    # The determinant methods, as SymPy names them.

    def _eval_det_bareiss(self, iszerofunc=_r._mat_expand_zero):
        return _r._mat_det_method(self._rs(), "bareiss", iszerofunc)

    def _eval_det_berkowitz(self):
        return self._det_block("berkowitz")

    def _eval_det_lu(self, iszerofunc=_iszero, simpfunc=None):
        return _r._mat_det_method(self._rs(), "lu", iszerofunc, simpfunc)

    def _eval_det_bird(self):
        return self._det_block("bird")

    def _eval_det_laplace(self):
        return self._det_block("laplace")

    def _det_block(self, method):
        if not self.is_square:
            raise NonSquareMatrixError()
        return _r._mat_det_method(self._rs(), method, None)


# det, rank, rref: shared native operations.
_r._native_install(MatrixBase, "MatrixBase")
# Preserve the source's static alias (including callable identity/introspection).
MatrixBase._sympify = staticmethod(sympify)

for _name, _op, _reflected in [
    ("__add__", "add", False),
    ("__radd__", "add", True),
    ("__sub__", "sub", False),
    ("__rsub__", "sub", True),
    ("__mul__", "mul", False),
    ("__rmul__", "mul", True),
    ("__matmul__", "matmul", False),
    ("__rmatmul__", "matmul", True),
    ("__truediv__", "truediv", False),
    ("__pow__", "pow", False),
]:
    setattr(
        MatrixBase,
        _name,
        _defer_to_matexpr(getattr(MatrixBase, _name), _op, _reflected),
    )


class DeferredVector(Symbol, NotIterable):
    """A vector whose components are deferred (e.g. for use with lambdify):
    ``DeferredVector("X")[4]`` is the symbol ``X[4]``."""

    # Not iterable, also to the native ``iterable`` checks (lambdify's).
    _iterable = False

    def __getitem__(self, i):
        if i == -0:
            i = 0
        if i < 0:
            raise IndexError("DeferredVector index out of range")
        return Symbol(f"{self.name}[{i}]")

    def __str__(self):
        from sympy_bela.printing import sstr

        return sstr(self)

    def __repr__(self):
        return f"DeferredVector('{self.name}')"


def _non_expr_warning(stacklevel=5):
    """SymPy's warning for a non-``Expr`` entry (a ``Poly``) in a matrix."""
    from sympy_bela.utilities.exceptions import sympy_deprecation_warning

    sympy_deprecation_warning(
        """
        non-Expr objects in a Matrix is deprecated. Matrix represents
        a mathematical matrix. To represent a container of non-numeric
        entities, Use a list of lists, TableForm, NumPy array, or some
        other data structure instead.
        """,
        deprecated_since_version="1.9",
        active_deprecations_target="deprecated-non-expr-in-matrix",
        stacklevel=stacklevel,
    )


# Shared-table operations (scaffolded by just/native/new_op.py).
import sys as _sys

classof = _r._native_function("classof", _sys.modules[__name__])
_mat_capture_key_layout = _r._native_function(
    "_mat_capture_key_layout", _sys.modules[__name__]
)
