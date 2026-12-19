"""Maxima syntax, as ``sympy.parsing.maxima``."""

from sympy_bela import _sympy_bela as _r

# Live source-module bindings consulted by the shared Maxima operations.
from sympy_bela.concrete.products import product  # noqa: F401
from sympy_bela.concrete.summations import Sum  # noqa: F401
from sympy_bela.functions.elementary.trigonometric import cos, sin  # noqa: F401

__all__ = ["parse_maxima"]


class MaximaHelpers:
    """Expression adapters used by the Maxima parser."""


_r._native_install(MaximaHelpers, "MaximaHelpers")


def parse_maxima(str, globals=None, name_dict={}):  # noqa: B006 - SymPy's signature
    return _r._parse_maxima(str, globals, name_dict)
