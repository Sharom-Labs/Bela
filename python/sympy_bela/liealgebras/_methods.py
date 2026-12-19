"""Remaining constructor and positive-root helpers for the Cartan types."""

from __future__ import annotations

import sys as _sys

import sympy_bela._sympy_bela as _r

_check = _r._native_function("_slim_lv1_lie_check", _sys.modules[__name__])
_positive_roots = _r._native_function(
    "_slim_lv1_lie_positive_roots", _sys.modules[__name__]
)
_diagrams = _r._native_function("_slim_lv1_lie_diagrams", _sys.modules[__name__])


def check(series, n):
    """``TypeX.__new__``'s check of the rank."""
    _check(series, n)


def positive_roots(self):
    """
    This method generates all the positive roots of
    the Lie algebra.  This is half of all of the roots;
    by multiplying all the positive roots by -1 we
    get the negative roots.
    """
    return dict(enumerate(_positive_roots(self.series, self.n), 1))


def dynkin_diagram(self):
    return _diagrams(self.series, self.n)[0]
