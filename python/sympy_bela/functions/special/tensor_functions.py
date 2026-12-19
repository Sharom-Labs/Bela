"""``KroneckerDelta``, ``LeviCivita`` and ``Eijk``
(``sympy.functions.special.tensor_functions``); the evaluation is in
Rust."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela.core import Tuple, sympify
from sympy_bela.core.function import DefinedFunction

__all__ = ["Eijk", "KroneckerDelta", "LeviCivita"]


class KroneckerDelta(DefinedFunction):
    """``KroneckerDelta(i, j)``: 1 if ``i == j``, else 0; with
    ``delta_range = (lo, hi)``, 0 for indices outside the range."""

    __slots__ = ()
    is_integer = True

    def __new__(cls, i, j, delta_range=None, **options):
        args = [sympify(i), sympify(j)]
        if delta_range is not None:
            args.append(Tuple(*delta_range))
        return DefinedFunction.__new__(cls, *args, **options)

    @property
    def delta_range(self):
        if len(self.args) > 2:
            return self.args[2]
        return None

    @property
    def indices(self):
        return self.args[0:2]

    # the second-quantization properties (the indices' below_fermi and
    # above_fermi assumptions)
    @property
    def is_above_fermi(self):
        return _r._kronecker_fermi(self)[0]

    @property
    def is_below_fermi(self):
        return _r._kronecker_fermi(self)[1]

    @property
    def is_only_above_fermi(self):
        return _r._kronecker_fermi(self)[2]

    @property
    def is_only_below_fermi(self):
        return _r._kronecker_fermi(self)[3]

    @property
    def indices_contain_equal_information(self):
        return _r._kronecker_fermi(self)[4]

    @property
    def preferred_index(self):
        return self.args[1 if _r._kronecker_fermi(self)[5] else 0]

    @property
    def killable_index(self):
        return self.args[0 if _r._kronecker_fermi(self)[5] else 1]


class LeviCivita(DefinedFunction):
    """The Levi-Civita symbol: 1 for an even permutation of the indices,
    -1 for an odd one and 0 for a repeated index."""

    __slots__ = ()
    is_integer = True


_r._register_more({"KroneckerDelta": KroneckerDelta, "LeviCivita": LeviCivita})

import sys as _f4sys

from sympy_bela import _sympy_bela as _f4

Eijk = _f4._native_function("Eijk", _f4sys.modules[__name__])
eval_levicivita = _f4._native_function("eval_levicivita", _f4sys.modules[__name__])
del _f4, _f4sys
