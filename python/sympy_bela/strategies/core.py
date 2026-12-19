"""Strategies that know nothing about expressions (``sympy.strategies.core``)."""

import sys as _sys
from sys import stdout  # noqa: F401

import sympy_bela._sympy_bela as _r

identity = _r._native_function("strategies.identity", _sys.modules[__name__])
chain = _r._native_function("strategies.chain", _sys.modules[__name__])
condition = _r._native_function("strategies.condition", _sys.modules[__name__])
null_safe = _r._native_function("strategies.null_safe", _sys.modules[__name__])
do_one = _r._native_function("strategies.do_one", _sys.modules[__name__])
exhaust = _r._native_function("strategies.exhaust", _sys.modules[__name__])
switch = _r._native_function("strategies.switch", _sys.modules[__name__])
_identity = _r._native_function("_identity", _sys.modules[__name__])
minimize = _r._native_function("strategies.minimize", _sys.modules[__name__])
memoize = _r._native_function("strategies.memoize", _sys.modules[__name__])
debug = _r._native_function("strategies.debug", _sys.modules[__name__])
tryit = _r._native_function("strategies.tryit", _sys.modules[__name__])
