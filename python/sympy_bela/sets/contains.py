"""SymPy's ``sympy.sets.contains``: ``Contains``, a shell over
``bela_sets`` (``contains.rs``)."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.core import sympify
from sympy_bela.core._boolalg import Boolean
from sympy_bela.core.function import _func_name
from sympy_bela.sets import Set, _evaluating, _rebuild_set

__all__ = ["Contains"]


class Contains(Boolean):
    """``Contains(x, s)``: whether ``x`` is in the set ``s``."""

    __slots__ = ()

    def __new__(cls, x, s, evaluate=None):
        x, s = sympify(x), sympify(s)
        if not isinstance(s, Set):
            raise TypeError(f"expecting Set, not {_func_name(s)}")
        if _evaluating(evaluate):
            return _r._set_new("Contains", [x, s])
        return _r._set_new("Contains", [x, s], evaluate=False)

    def __reduce__(self):
        return (_rebuild_set, ("Contains", self.args))

    __eq__ = Set.__eq__
    __ne__ = Set.__ne__
    __hash__ = Set.__hash__


_r._register_more({"Contains": Contains})
_r._native_install(Contains, "Contains")
