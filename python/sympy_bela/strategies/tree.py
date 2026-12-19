"""Strategic trees of rules (``sympy.strategies.tree``)."""

import sys as _sys
from functools import partial as partial  # noqa: PLC0414 - live source global

import sympy_bela._sympy_bela as _r
from sympy_bela._sympy_bela.strategies.tree import allresults as allresults
from sympy_bela._sympy_bela.strategies.tree import brute as brute
from sympy_bela.strategies.core import chain, minimize  # noqa: F401 - live source globals
from sympy_bela.strategies.core import identity as identity  # noqa: PLC0414 - captured default

treeapply = _r._native_function("treeapply", _sys.modules[__name__])
greedy = _r._native_function("strategies.greedy", _sys.modules[__name__])
