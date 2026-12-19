"""Helpers shared by the matrix classes (``sympy.matrices.utilities``
and the private helpers of ``matrixbase.py``)."""

from __future__ import annotations

import sys as _sys
from collections.abc import Iterable
from contextlib import ContextDecorator as _ContextDecorator
from operator import index as _index

from sympy_bela import _sympy_bela as _r
from sympy_bela.core import Integer, Symbol, sympify


def _is_sequence(i):
    """SymPy's ``is_sequence``."""
    return (
        hasattr(i, "__getitem__") and hasattr(i, "__iter__") and not isinstance(i, str)
    )


def _as_int(n):
    """SymPy's ``as_int(n)`` (strict)."""
    try:
        if isinstance(n, bool):
            raise TypeError
        return _index(n)
    except TypeError:
        raise ValueError(f"{n} is not an integer") from None


def _fuzzy_and(args):
    rv = True
    for ai in args:
        if ai is None:
            rv = None
        elif not ai:
            return False
    return rv


_EIGENVALS_ERROR = (
    "It is not always possible to express the eigenvalues of a matrix "
    "of size 5x5 or higher in radicals. "
    "We have CRootOf, but domains other than the rationals are not "
    "currently supported. "
    "If there are no symbols in the matrix, "
    "it should still be possible to compute numeric approximations "
    "of the eigenvalues using "
    "M.evalf().eigenvals() or M.charpoly().nroots()."
)


def _isimp_off(e):
    """``_get_intermediate_simp()(e)``: ``dotprodsimp`` only when turned
    on."""
    return _r._dotprodsimp(e) if _r._get_dotprodsimp() is True else e


def _fuzzy_or(args):
    rv = False
    for ai in args:
        if ai is True:
            return True
        if ai is None:
            rv = None
    return rv


def _simplify(expr):
    """``simplify(expr)`` (SymPy's wrapper avoiding circular imports)."""
    from sympy_bela.simplify import simplify

    return simplify(expr)


def _iszero(x):
    """Returns True if x is zero."""
    return getattr(x, "is_zero", None)


def a2idx(j, n=None):
    """Return integer after making positive and validating against n."""
    if not isinstance(j, int):
        jindex = getattr(j, "__index__", None)
        if jindex is not None:
            j = jindex()
        else:
            raise IndexError(f"Invalid index a[{j!r}]")
    if n is not None:
        if j < 0:
            j += n
        if not (j >= 0 and j < n):
            raise IndexError(f"Index out of range: a[{j}]")
    return int(j)


def _flatten(seq):
    out = []
    for x in seq:
        if isinstance(x, (list, tuple)):
            out.extend(_flatten(x))
        else:
            out.append(x)
    return out


classof = _r._native_function("classof", _sys.modules[__name__])


def _coerce_operand(self, other):
    """Convert other to a Matrix, or check for possible scalar."""
    other = _r._dialect_object(other)
    is_Matrix = getattr(other, "is_Matrix", None)
    if is_Matrix:
        return other, "is_matrix"
    if is_Matrix is None:
        shape = getattr(other, "shape", None)
        if (isinstance(shape, tuple) and len(shape) == 2) or (
            hasattr(other, "rows") and hasattr(other, "cols")
        ):
            return type(self)(other), "is_matrix"
    if not isinstance(other, Iterable):
        return other, "possible_scalar"
    return None, "invalid_type"


def _is_matrix_expr(other):
    """Whether ``other`` is a symbolic matrix expression (not explicit)."""
    return getattr(other, "is_MatrixExpr", False) and not getattr(
        other, "_class_priority", None
    )


def _defer_to_matexpr(method, op, reflected):
    """``call_highest_priority``: an explicit matrix with a matrix expression
    (of higher ``_op_priority``) leaves the operation to the expression."""

    name = method.__name__
    swapped = name.replace("__r", "__") if reflected else name.replace("__", "__r", 1)

    def wrapper(self, other):
        # Any other operand of higher priority (a tensor, say) handles it.
        priority = getattr(other, "_op_priority", None)
        if (
            priority is not None
            and priority > self._op_priority
            and not _is_matrix_expr(other)
            and hasattr(other, swapped)
        ):
            return getattr(other, swapped)(self)
        if _is_matrix_expr(other):
            a, b = (
                (other, self.as_immutable())
                if reflected
                else (self.as_immutable(), other)
            )
            r = _r._mat_binop(op, a, b)
            return NotImplemented if r is None else r
        return method(self, other)

    wrapper.__name__ = method.__name__
    wrapper.__doc__ = method.__doc__
    return wrapper


def _unify_with_other(self, other):
    """Unify self and other into a single matrix type, or check for scalar."""
    other, T = _coerce_operand(self, other)
    if T == "is_matrix":
        typ = classof(self, other)
        if typ != self.__class__:
            self = typ(self)
        if typ != other.__class__:
            other = typ(other)
    return self, other, T


def _stored(e):
    """Whether SymPy's sparse representation stores an entry."""
    return not (isinstance(e, Integer) and e == 0)


def _sparse_creation_inputs(m):
    """``SparseMatrix._handle_creation_inputs`` for a (possibly ragged) list
    of rows: the shape and the nonzero entries."""
    if not any(_is_sequence(r) for r in m):
        rows = len(m)
        smat = {(i, 0): sympify(v) for i, v in enumerate(m) if v != 0}
        return rows, 1 if rows else 0, smat
    rows = len(m)
    cols = max((len(r) if _is_sequence(r) else 1) for r in m) if m else 0
    smat = {}
    for i, r in enumerate(m):
        r = r if _is_sequence(r) else [r]
        for j, v in enumerate(r):
            v = sympify(v)
            if v != 0:
                smat[(i, j)] = v
    return rows, cols, smat


def _uniquely_named_symbol(xname, exprs, modify, compare=str):
    """SymPy's ``uniquely_named_symbol``."""
    x = xname.name if isinstance(xname, Symbol) else str(xname)
    names = set()
    for e in exprs:
        names |= {s.name for s in e.free_symbols if isinstance(s, Symbol)}
    while any(x == compare(s) for s in names):
        x = modify(x)
    return Symbol(x)


class _DotprodsimpState:
    """SymPy's thread-local ``_dotprodsimp_state``: ``state`` is the
    setting of the innermost ``with dotprodsimp(x):`` (None outside)."""

    @property
    def state(self):
        return _r._get_dotprodsimp()

    @state.setter
    def state(self, value):
        _r._set_dotprodsimp(value)


_dotprodsimp_state = _DotprodsimpState()


class _GeneratorContextManager(_ContextDecorator):
    pass


_r._native_install(_GeneratorContextManager, "_GeneratorContextManager")


_dotprodsimp_generator = _r._native_function(
    "matrices.utilities.wrapped.dotprodsimp", _sys.modules[__name__]
)
dotprodsimp = _r._native_function(
    "matrices.utilities.dotprodsimp", _sys.modules[__name__]
)
dotprodsimp.__wrapped__ = _dotprodsimp_generator
_get_intermediate_simp_bool = _r._native_function(
    "_get_intermediate_simp_bool", _sys.modules[__name__]
)
