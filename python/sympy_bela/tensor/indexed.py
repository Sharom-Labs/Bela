"""Indexed scalar expressions; constructors and semantics live in Rust."""

import sympy_bela._sympy_bela as _r
from sympy_bela.core import Expr
from sympy_bela.utilities.iterables import NotIterable

IndexException = _r.IndexException
IndexException.__module__ = __name__


class Idx(Expr):
    __slots__ = ()
    is_integer = True
    is_finite = True
    is_real = True
    is_symbol = True
    is_Atom = True
    _diff_wrt = True

    def __new__(cls, label, range=None, **kw_args):
        return _r._native_function("_slim_te1_indexed_new")("Idx", label, [range])

    label = property(lambda self: self.args[0])
    name = property(lambda self: str(self.label))
    lower = property(lambda self: _r._native_function("_slim_te1_indexed_bounds")(self)[0])
    upper = property(lambda self: _r._native_function("_slim_te1_indexed_bounds")(self)[1])


class IndexedBase(Expr, NotIterable):
    is_symbol = True
    is_Atom = True
    _iterable = False

    def __new__(cls, label, shape=None, *, offset=0, strides=None, **kw_args):
        obj = _r._native_function("_slim_te1_indexed_new")("IndexedBase", label, [shape], kw_args)
        if isinstance(obj, IndexedBase):
            _r._native_function("_slim_te1_indexed_layout")(obj, (offset, strides))
        return obj

    def __getitem__(self, indices, **kwargs):
        from sympy_bela.core import Tuple

        indices = indices if isinstance(indices, (list, tuple, Tuple)) else (indices,)
        _r._native_function("_slim_te1_indexed_check_rank")(self, len(indices))
        return Indexed(self, *indices, **kwargs)

    label = property(lambda self: self.args[0])
    shape = property(lambda self: _r._native_function("_slim_te1_indexed_shape")(self))
    name = property(lambda self: str(self.label))
    offset = property(lambda self: _r._native_function("_slim_te1_indexed_layout")(self)[0])
    strides = property(lambda self: _r._native_function("_slim_te1_indexed_layout")(self)[1])
    assumptions0 = property(lambda self: _r._native_function("_slim_te1_indexed_facts")(self))


class Indexed(Expr):
    __slots__ = ()
    is_Indexed = True
    is_symbol = True
    is_Atom = True
    _diff_wrt = True
    _iterable = False

    def __new__(cls, base, *args, **kw_args):
        return _r._native_function("_slim_te1_indexed_new")("Indexed", base, list(args))

    def __getattr__(self, name):
        # The native Base's assumption fallback must not mask the exception
        # from a property forwarded to an array-like base.
        if name == "shape":
            return _r._native_function("_slim_te1_indexed_shape")(self)
        if name == "free_symbols":
            return set(_r.free_symbols(self))
        return super().__getattr__(name)

    base = property(lambda self: self.args[0])
    indices = property(lambda self: self.args[1:])
    rank = property(lambda self: len(self.args) - 1)
    name = property(lambda self: str(self))
    shape = property(lambda self: _r._native_function("_slim_te1_indexed_shape")(self))
    ranges = property(lambda self: [_r._native_function("_slim_te1_indexed_bounds")(i) for i in self.indices])
    assumptions0 = property(lambda self: _r._native_function("_slim_te1_indexed_facts")(self))


_r._register_more({c.__name__: c for c in (Idx, IndexedBase, Indexed)})
__all__ = ["Idx", "IndexException", "Indexed", "IndexedBase"]
