"""SymPy's ``sympy.sets.powerset``: ``PowerSet``, a shell over
``bela_sets::powerset``."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.core.sympify import _sympify
from sympy_bela.sets import Set

__all__ = ["PowerSet"]


class PowerSet(Set):
    """``PowerSet(arg)``: the set of the subsets of the set ``arg``."""

    __slots__ = ()

    def __new__(cls, arg, evaluate=None):
        return _r._set_new("PowerSet", [_sympify(arg)])

    @property
    def arg(self):
        return self.args[0]

    def __len__(self):
        return 2 ** len(self.arg)

    def __iter__(self):
        return _r._power_set_iter(iter(self.arg))


_r._register_more({"PowerSet": PowerSet})
