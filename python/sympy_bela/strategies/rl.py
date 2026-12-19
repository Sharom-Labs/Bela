"""Rules for one node of an expression tree (``sympy.strategies.rl``)."""

import sys as _sys

import sympy_bela._sympy_bela as _r
from sympy_bela._sympy_bela.strategies.rl import glom as glom
from sympy_bela.core.basic import Basic as _Basic

new = _Basic.__new__

unpack = _r._native_function("rl.unpack", _sys.modules[__name__])
subs = _r._native_function("rl.subs", _sys.modules[__name__])
distribute = _r._native_function("rl.distribute", _sys.modules[__name__])
rebuild = _r._native_function("rl.rebuild", _sys.modules[__name__])
sort = _r._native_function("rl.sort", _sys.modules[__name__])
flatten = _r._native_function("rl.flatten", _sys.modules[__name__])
rm_id = _r._native_function("rl.rm_id", _sys.modules[__name__])
