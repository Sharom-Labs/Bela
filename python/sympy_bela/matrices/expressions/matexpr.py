"""``MatrixExpr``, ``MatrixSymbol`` and ``MatrixElement``
(``sympy.matrices.expressions.matexpr``).

The classes are shells over the native matrix nodes; construction, shapes,
indexing, ``doit`` and the arithmetic are in Rust
(``bela_matrices::expressions``).
"""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.core import Expr, Integer, Symbol
from sympy_bela.core.sympify import _sympify
from sympy_bela.kind import UndefinedKind
from sympy_bela.matrices.kind import MatrixKind
from sympy_bela.strings import Str

__all__ = ["MatrixElement", "MatrixExpr", "MatrixSymbol", "matrix_symbols"]


def _new(cls, *args, evaluate=False, check=True):
    """``cls(*args)`` of a native matrix class."""
    return _r._mat_new(cls.__name__, [_sympify(a) for a in args], evaluate, check)


def _method(name):
    def method(self):
        return _r._mat_method(name, self)

    method.__name__ = name
    return method


class MatrixExpr(Expr):
    """A matrix expression: an abstract matrix of a given shape."""

    __slots__ = ()
    is_commutative = False

    # Not iterable for `iterable()`; explicit matrices are.
    _iterable = False
    _op_priority = 11.0

    is_Matrix = True
    is_MatrixExpr = True
    is_Inverse = False
    is_Transpose = False
    is_ZeroMatrix = False
    is_MatAdd = False
    is_MatMul = False
    is_number = False
    is_symbol = False
    is_scalar = False

    kind = MatrixKind()

    def __new__(cls, *args, **kwargs):
        # Concrete matrix shells own their native constructors. The base
        # also supports user-defined Expr subclasses, just as Basic does.
        return Expr.__new__(cls, *args, **kwargs)

    def _eval_derivative(self, x):
        return _r._mat_eval_derivative(self, x)

    @property
    def shape(self):
        return _r._mat_shape(self)

    @property
    def rows(self):
        return self.shape[0]

    @property
    def cols(self):
        return self.shape[1]

    @property
    def is_square(self):
        return _r._mat_is_square(self)

    @property
    def is_Identity(self):
        return _r._mat_is_identity(self)

    def __abs__(self):
        raise NotImplementedError

    def __matmul__(self, other):
        r = _r._mat_binop("matmul", self, other)
        return NotImplemented if r is None else r

    def __rmatmul__(self, other):
        r = _r._mat_binop("matmul", other, self)
        return NotImplemented if r is None else r

    def _is_shape_symbolic(self):
        return bool(_r._mat_method("is_shape_symbolic", self))

    _eval_transpose = _method("_eval_transpose")
    _eval_adjoint = _method("_eval_adjoint")
    _eval_conjugate = _method("_eval_conjugate")
    _eval_inverse = _method("_eval_inverse")
    _eval_trace = _method("_eval_trace")
    _eval_determinant = _method("_eval_determinant")

    @property
    def T(self):
        return self.transpose()

    @property
    def I(self):
        return self.inverse()

    def _entry(self, i, j, **kwargs):
        return _r._mat_entry(self, _sympify(i), _sympify(j))

    def __getitem__(self, key):
        from sympy_bela.matrices.expressions.slice import MatrixSlice

        if not isinstance(key, tuple) and isinstance(key, slice):
            return MatrixSlice(self, key, (0, None, 1))
        if isinstance(key, tuple) and len(key) == 2:
            i, j = key
            if isinstance(i, slice) or isinstance(j, slice):
                return MatrixSlice(self, i, j)
            return _r._mat_getitem(self, _sympify(i), _sympify(j))
        if isinstance(key, (int, Integer)) and not isinstance(key, bool):
            return _r._mat_getitem_flat(self, _sympify(key))
        if isinstance(key, Expr):
            raise IndexError(
                "Only integers may be used when addressing the matrix with a "
                "single index."
            )
        raise IndexError(f"Invalid index, wanted {self}[i,j]")

    def __array__(self, dtype=object, copy=None):
        if copy is not None and not copy:
            raise TypeError(
                "Cannot implement copy=False when converting Matrix to ndarray"
            )
        from numpy import empty

        a = empty(self.shape, dtype=object)
        for i in range(self.rows):
            for j in range(self.cols):
                a[i, j] = self[i, j]
        return a

    def expand(self, *args, **hints):
        return _r._mat_expand(self, bool(hints.get("kroneckerproduct", False)))

    def _eval_simplify(self, **kwargs):
        from sympy_bela._sympy_bela.simplify import simplify

        if not self.args:
            return self
        return self.func(*[simplify(x, **kwargs) for x in self.args])


_r._native_install(MatrixExpr, "MatrixExpr")


class MatrixSymbol(MatrixExpr):
    """A symbol standing for a matrix of shape ``(n, m)``:
    ``MatrixSymbol('A', 3, 4)``."""

    __slots__ = ()

    is_symbol = True
    _diff_wrt = True

    def __new__(cls, name, n, m):
        n, m = _sympify(n), _sympify(m)
        if isinstance(name, str):
            name = Str(name)
        return _r._mat_symbol_new(cls, [_sympify(name), n, m])

    def __getnewargs__(self):
        return (self.args[0], self.args[1], self.args[2])

    @property
    def name(self):
        return self.args[0].name

    def expand(self, *args, **hints):
        return _r._mat_expand(self, bool(hints.get("kroneckerproduct", False)))

    def _eval_simplify(self, **kwargs):
        return self


class MatrixElement(Expr):
    """The entry ``(i, j)`` of a matrix: ``A[i, j]``."""

    __slots__ = ()
    is_commutative = True

    _diff_wrt = True
    is_symbol = True
    kind = UndefinedKind

    def __new__(cls, name, n, m):
        n, m = _sympify(n), _sympify(m)
        if isinstance(name, str):
            return _r._mat_new("MatrixElement", [Symbol(name), n, m], False, False)
        return _r._mat_new("MatrixElement", [_sympify(name), n, m])

    def _eval_derivative(self, x):
        return _r._mat_eval_derivative(self, x)

    parent = property(lambda self: self.args[0])
    i = property(lambda self: self.args[1])
    j = property(lambda self: self.args[2])

    @property
    def symbol(self):
        return self.args[0]

    @property
    def indices(self):
        return self.args[1:]


def matrix_symbols(expr):
    """The matrix symbols of ``expr``."""
    return [sym for sym in expr.free_symbols if sym.is_Matrix]


def _make_matrix(x):
    from sympy_bela.matrices.immutable import ImmutableDenseMatrix

    if isinstance(x, MatrixExpr):
        return x
    return ImmutableDenseMatrix([[x]])


_r._register_more({c.__name__: c for c in (MatrixSymbol, MatrixElement)})
_r._native_install(MatrixElement, "MatrixElement")
