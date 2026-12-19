"""Strategies built from the others (``sympy.strategies.tools``)."""

import sys as _sys

import sympy_bela._sympy_bela as _r
from sympy_bela._sympy_bela.strategies.tools import canon as canon
from sympy_bela._sympy_bela.strategies.tools import subs as subs
from sympy_bela.strategies.core import switch  # noqa: F401

typed = _r._native_function("strategies.typed", _sys.modules[__name__])
