"""SymPy's ``sympy.core.symbol``: ``Symbol``, ``Dummy``, ``Wild`` and ``symbols``.

The constructors, methods and ``symbols`` are Rust
(``sympy_bela._sympy_bela.core.symbol``), bound here to SymPy's classes.
"""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.core.symbol as _s
from sympy_bela._sympy_bela.core.symbol import (  # noqa: F401
    _rebuild_dummy,
    _rebuild_symbol,
    _rebuild_wild,
    _symbol,
    uniquely_named_symbol,
    var,
)

_uniquely_named_symbol = uniquely_named_symbol


class _DummyCount:
    """``Dummy._count``: the engine's count of numbered Dummies."""

    def __get__(self, obj, cls=None):
        return _s._dummy_count()


class _DummyType(type):
    """Routes SymPy's ``Dummy._count = n`` to the engine's counter (SymPy
    keeps the count in that class attribute)."""

    def __setattr__(cls, name, value):
        if name == "_count" and isinstance(cls.__dict__.get(name), _DummyCount):
            _s._set_dummy_count(value)
            return
        super().__setattr__(name, value)


from sympy_bela._sympy_bela.core.cache import cacheit
from sympy_bela.core._boolalg import Boolean
from sympy_bela.core.basic import Basic
from sympy_bela.core.expr import AtomicExpr


class Symbol(AtomicExpr, Boolean):
    """A symbol, optionally with assumptions: ``Symbol("x", positive=True)``."""

    __slots__ = ()

    is_Symbol = True
    is_symbol = True
    _diff_wrt = True

    def __new__(cls, name, **assumptions):
        return _s.symbol_new(cls, name, **assumptions)

    # SymPy's uncached constructor, which subclasses' ``__new__`` call.
    __xnew__ = staticmethod(_s.symbol_xnew)

    name = _r.Base._name
    kind = Basic.kind  # not Boolean's
    _sanitize = staticmethod(_s._sanitize)

    @cacheit
    def sort_key(self, order=None):
        # A symbol is atomic: monomial order does not affect its key.
        return super().sort_key()

    def __reduce__(self):
        return _s.symbol_reduce(self)


# is_constant: a shared native operation.
_r._native_install(Symbol, "Symbol")


class Dummy(Symbol, metaclass=_DummyType):
    """A symbol distinct from every other, even one with the same name:
    ``Dummy("x") != Dummy("x")``. Prints as ``_x``."""

    __slots__ = ()
    is_Dummy = True

    __new__ = _s.dummy_new
    dummy_index = _r.Base._dummy_index
    _count = _DummyCount()

    def __reduce__(self):
        return _s.dummy_reduce(self)


class Wild(Symbol):
    """A symbol that matches anything in a pattern, except expressions
    containing one of ``exclude`` and those for which a function in
    ``properties`` is false: ``(3*x**2).match(Wild("a")*x)`` is
    ``{a_: 3*x}``. Prints as ``a_``."""

    __slots__ = ()
    is_Wild = True

    __new__ = _s.wild_new
    exclude = property(_s.wild_exclude)
    properties = property(_s.wild_properties)

    def __getnewargs__(self):
        return _s.wild_getnewargs(self)

    def __reduce__(self):
        return _s.wild_reduce(self)


# A shared native operation.
symbols = _r._native_function("symbols", sys.modules[__name__])


def __getattr__(name):
    # SymPy's names defined in modules that need this one.
    if name == "Str":
        from sympy_bela.strings import Str

        return Str
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}")


# The core modules after this one, loaded in order before the names
# used from them are imported.
__import__("sympy_bela.core.intfunc")

_r._native_install(Wild, "Wild")

disambiguate = _r._native_function("disambiguate", sys.modules[__name__])
