"""The classes of SymPy's ``sympy.core.operations`` (associative
operations), defined ahead of the Boolean functions, which are lattice
operations too; ``sympy_bela.core.operations`` exports them.

The constructors and methods are Rust (``sympy_bela._sympy_bela.core.operations``),
bound here to SymPy's classes.
"""

from __future__ import annotations

import sympy_bela._sympy_bela.core.operations as _o
from sympy_bela._sympy_bela.core.operations import AssocOpDispatcher  # noqa: F401
from sympy_bela.core.basic import Basic


class AssocOp(Basic):
    """An associative operation, as SymPy's ``AssocOp``: a subclass sets
    ``identity`` and may override ``flatten``; ``Add`` and ``Mul`` are
    bela's own."""

    __module__ = "sympy_bela.core.operations"

    __slots__ = ()
    _args_type = None

    __new__ = _o.assoc_new
    _from_args = classmethod(_o.from_args)
    flatten = classmethod(_o.flatten)

    def _new_rawargs(self, *args, reeval=True, **kwargs):
        return _o.new_rawargs(self, *args)


class _InstanceDefault:
    """A computed attribute that an instance may set, as SymPy's
    ``LatticeOp`` sets ``obj._argset`` in ``__new__`` (a subclass without
    ``__slots__`` may do the same): a non-data descriptor, so a value in the
    instance's ``__dict__`` takes precedence over ``fget``."""

    __slots__ = ("fget",)

    def __init__(self, fget):
        self.fget = fget

    def __get__(self, obj, cls=None):
        return self if obj is None else self.fget(obj)


class ShortCircuit(Exception):
    """Raised by ``LatticeOp._new_args_filter`` for the ``zero`` element."""

    __module__ = "sympy_bela.core.operations"


class LatticeOp(AssocOp):
    """A join or meet of a lattice, as SymPy's ``LatticeOp``: commutative,
    associative and idempotent, with an ``identity`` and a ``zero``
    (which absorbs everything)."""

    __module__ = "sympy_bela.core.operations"

    __slots__ = ()
    is_commutative = True

    __new__ = _o.lattice_new
    _new_args_filter = classmethod(_o.new_args_filter)
    _argset = _InstanceDefault(_o.argset)
    _compare_pretty = staticmethod(_o.compare_pretty)


#: bela classes whose methods count as a user class's own hooks.
_HOOK_BASES = frozenset({AssocOp, LatticeOp})

from sympy_bela import _sympy_bela as _speed7

# Keep the existing carriers and typed constructors. CO2's standalone native
# families use private class keys, not replacements for these runtime classes.
_speed7._native_install(AssocOp, "AssocOp")
_speed7._native_install(LatticeOp, "LatticeOp")
