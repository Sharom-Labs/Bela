"""SymPy's ``sympy.series.limits``: ``Limit`` and ``limit``, computed in
Rust (``sympy_bela._sympy_bela.series``)."""

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.series as _s
from sympy_bela._sympy_bela.series import limit
from sympy_bela.core.expr import Expr

__all__ = ["Limit", "heuristics", "limit"]


class Limit(Expr):
    """An unevaluated limit, ``Limit(e, z, z0, dir)``; ``doit()``
    evaluates it."""

    __slots__ = ()
    __new__ = _s.limit_new


_r._register_more({"Limit": Limit})
_r._native_install(Limit, "Limit")

import sys as _sys

heuristics = _r._native_function("heuristics", _sys.modules[__name__])
