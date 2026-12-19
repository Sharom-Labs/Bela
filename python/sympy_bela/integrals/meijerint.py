"""Native Meijer-G integration (algorithm and formula rules live in Rust)."""

import sys

from sympy_bela import _sympy_bela
from sympy_bela.core.symbol import Dummy
from sympy_bela.core.sympify import sympify

z = Dummy("z")


class _CoeffExpValueError(ValueError):
    """
    Exception raised by _get_coeff_exp, for internal use only.
    """


def _rewrite_single(f, x, recursive=True):
    return _sympy_bela._meijer_rewrite_single(sympify(f), sympify(x), bool(recursive))


def _rewrite1(f, x, recursive=True):
    return _sympy_bela._meijer_rewrite1(sympify(f), sympify(x), bool(recursive))


def _inflate_g(g, n):
    return _sympy_bela._meijer_inflate(sympify(g), int(n))


def _create_lookup_table(table):
    import sympy_bela.sympy as sympy_bela

    for names, formula, terms, condition in _sympy_bela._meijer_lookup(z):
        key = tuple(getattr(sympy_bela, name) for name in names)
        table.setdefault(key, []).append((formula, terms, condition, True))


import sympy_bela._sympy_bela as _r

meijerint_definite = _r._native_function("meijerint_definite", sys.modules[__name__])
meijerint_indefinite = _r._native_function(
    "meijerint_indefinite", sys.modules[__name__]
)
meijerint_inversion = _r._native_function("meijerint_inversion", sys.modules[__name__])
