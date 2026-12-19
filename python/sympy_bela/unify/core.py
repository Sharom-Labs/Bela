"""Unification of trees with lists of children (``sympy.unify.core``)."""

import sys as _sys

import sympy_bela._sympy_bela as _r
from sympy_bela._sympy_bela.unify.core import *

unify = _r._native_function("unify.core.unify", _sys.modules[__name__])
occur_check = _r._native_function("unify.occur_check", _sys.modules[__name__])
unpack = _r._native_function("unify.unpack", _sys.modules[__name__])
index = _r._native_function("index", _sys.modules[__name__])
partition = _r._native_function("unify.partition", _sys.modules[__name__])
assoc = _r._native_function("unify.assoc", _sys.modules[__name__])
is_args = _r._native_function("is_args", _sys.modules[__name__])
allcombinations = _r._native_function("allcombinations", _sys.modules[__name__])
