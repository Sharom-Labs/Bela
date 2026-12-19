"""SymPy's ``sympy.plotting.intervalmath.lib_interval``: elementary
functions over intervals (in Rust)."""

from sympy_bela._sympy_bela.plotting.intervalmath.lib_interval import (
    And,
    Or,
    asinh,
    imax,
    imin,
    interval,
    tan,
    tanh,
)

__all__ = [
    "Abs",
    "And",
    "Or",
    "acos",
    "acosh",
    "asin",
    "asinh",
    "atan",
    "atanh",
    "ceil",
    "cos",
    "cosh",
    "exp",
    "floor",
    "imax",
    "imin",
    "interval",
    "log",
    "log10",
    "sin",
    "sinh",
    "sqrt",
    "tan",
    "tanh",
]


# Shared-table interval functions; scalar function names remain independent.
import sys as _sys

from sympy_bela import _sympy_bela as _r

Abs = _r._native_function("intervalmath.Abs", _sys.modules[__name__])
acos = _r._native_function("intervalmath.acos", _sys.modules[__name__])
asin = _r._native_function("intervalmath.asin", _sys.modules[__name__])
atan = _r._native_function("intervalmath.atan", _sys.modules[__name__])
ceil = _r._native_function("intervalmath.ceil", _sys.modules[__name__])
exp = _r._native_function("intervalmath.exp", _sys.modules[__name__])
floor = _r._native_function("intervalmath.floor", _sys.modules[__name__])
log = _r._native_function("intervalmath.log", _sys.modules[__name__])
log10 = _r._native_function("intervalmath.log10", _sys.modules[__name__])
sinh = _r._native_function("intervalmath.sinh", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
sin = _r._native_function("intervalmath.sin", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
cos = _r._native_function("intervalmath.cos", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
sqrt = _r._native_function("intervalmath.sqrt", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
acosh = _r._native_function("intervalmath.acosh", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
atanh = _r._native_function("intervalmath.atanh", _sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
cosh = _r._native_function("intervalmath.cosh", _sys.modules[__name__])
