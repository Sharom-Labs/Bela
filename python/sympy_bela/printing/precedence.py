"""Precedence metadata and the shared native operations."""
import sys as _sys
import sympy_bela._sympy_bela as _r

__all__ = ["PRECEDENCE", "PRECEDENCE_VALUES", "PRECEDENCE_FUNCTIONS", "PRECEDENCE_TRADITIONAL", "precedence", "precedence_traditional"]
PRECEDENCE, PRECEDENCE_VALUES, PRECEDENCE_TRADITIONAL, _FUNCTIONS = _r._precedence_tables()
precedence = _r._native_function("precedence", _sys.modules[__name__])
precedence_traditional = _r._native_function("precedence_traditional", _sys.modules[__name__])
precedence_Integer = _r._native_function("precedence_Integer", _sys.modules[__name__])
precedence_Mul = _r._native_function("precedence_Mul", _sys.modules[__name__])
precedence_Rational = _r._native_function("precedence_Rational", _sys.modules[__name__])
precedence_Float = _r._native_function("precedence_Float", _sys.modules[__name__])
precedence_PolyElement = _r._native_function("precedence_PolyElement", _sys.modules[__name__])
precedence_FracElement = _r._native_function("precedence_FracElement", _sys.modules[__name__])
precedence_UnevaluatedExpr = _r._native_function("precedence_UnevaluatedExpr", _sys.modules[__name__])

PRECEDENCE_FUNCTIONS = {name: globals()["precedence_" + name] for name in _FUNCTIONS}
