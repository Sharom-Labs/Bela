"""``sympy.simplify.radsimp``: ``radsimp``, ``collect`` and the
functions around them (in Rust,
``sympy_bela._sympy_bela.simplify``)."""

import sys as _native_sys

import sympy_bela._sympy_bela as _native_r
import sympy_bela._sympy_bela as _r
from sympy_bela._sympy_bela.simplify import (  # noqa: F401 - preserve re-exported aliases
    _split_gcd,
    collect,
    collect_abs,
    collect_const,
    collect_sqrt,
    denom,
    fraction,
    numer,
    rad_rationalize,
    radsimp,
    rcollect,
    split_surds,
)

__all__ = [
    "collect",
    "collect_abs",
    "collect_const",
    "collect_sqrt",
    "denom",
    "denom_expand",
    "fraction",
    "fraction_expand",
    "numer",
    "numer_expand",
    "rad_rationalize",
    "radsimp",
    "rcollect",
    "split_surds",
]


def _unevaluated_Add(*args):
    """An unevaluated sum of ``args``, its numbers combined and terms
    sorted (SymPy's ``_unevaluated_Add``)."""
    return _r.unevaluated_add(args)


numer_expand = _native_r._native_function("numer_expand", _native_sys.modules[__name__])
denom_expand = _native_r._native_function("denom_expand", _native_sys.modules[__name__])
fraction_expand = _native_r._native_function(
    "fraction_expand", _native_sys.modules[__name__]
)
# SymPy's aliases: the same objects under both names.
expand_numer = numer_expand
expand_denom = denom_expand
expand_fraction = fraction_expand
