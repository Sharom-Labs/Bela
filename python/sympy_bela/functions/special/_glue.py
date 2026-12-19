"""Shared glue of the special-function classes."""

import sympy_bela._sympy_bela.functions.special as _sp
from sympy_bela.core.expr import Expr
from sympy_bela.core.function import DefinedFunction
from sympy_bela.core.sympify import sympify


class _SpecialFunction(DefinedFunction):
    """A built-in special function. ``_index_args`` are the (1-based)
    argument numbers whose ``fdiff`` raises ``ArgumentIndexError`` in
    SymPy; the others are differentiated in Rust."""

    __slots__ = ()
    _index_args: tuple = ()

    def fdiff(self, argindex=1):
        return _sp.index_fdiff(self, argindex)

    def _eval_is_meromorphic(self, x, a):
        # The shared `Expr.is_meromorphic` (the engine decides for the
        # built-in functions).
        return Expr.is_meromorphic(self, x, sympify(a))
