"""Branching strategies that know nothing about expressions
(``sympy.strategies.branch.core``)."""

import sys as _sys

import sympy_bela._sympy_bela as _r
from sympy_bela._sympy_bela.strategies.branch.core import *

identity = _r._native_function("branch.identity", _sys.modules[__name__])
