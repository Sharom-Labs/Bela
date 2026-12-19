"""Helpers of ``sympy.polys.polyutils``; they run in Rust
(``sympy_bela._sympy_bela.polys.polyutils``)."""

import sympy_bela._sympy_bela as _r
from sympy_bela._sympy_bela.polys.polyutils import *
from sympy_bela.polys.polyerrors import GeneratorsError  # noqa: F401 - source exception binding

__all__ = [
    "_analyze_gens",
    "_nsort",
    "_sort_factors",
    "_sort_gens",
    "_unify_gens",
    "dict_from_expr",
    "expr_from_dict",
    "parallel_dict_from_expr",
]

# SymPy's aliases.
basic_from_dict = expr_from_dict
dict_from_basic = dict_from_expr
parallel_dict_from_basic = parallel_dict_from_expr


def _nsort(roots, separated=False):
    """Sort numerical roots: the real ones first, then by real and
    imaginary part."""
    real, other = _r._nsort(list(roots), bool(separated))
    return (real, other) if separated else real


def _illegal():
    from sympy_bela.core import S

    return (S.NaN, S.Infinity, S.NegativeInfinity, S.ComplexInfinity)


illegal_types = [type(obj) for obj in _illegal()]
finf = [float(i) for i in _illegal()[1:3]]


class PicklableWithSlots:
    """Mixin allowing objects with slots to be pickled."""

    __slots__ = ()


_r._native_install(PicklableWithSlots, "PicklableWithSlots")


class IntegerPowerable:
    """Mixin for classes supporting multiplication and integer powers."""


_r._native_install(IntegerPowerable, "IntegerPowerable")


# Shared-table operations (scaffolded by just/new_op.py).
import sys as _sys

_dict_reorder = _r._native_function("_dict_reorder", _sys.modules[__name__])
