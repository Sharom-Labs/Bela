"""SymPy's ``sympy.core.evalf``: numerical evaluation."""

from __future__ import annotations

import sys

import sympy_bela._sympy_bela as _r
import sympy_bela._sympy_bela.core.evalf as _ev
from sympy_bela._sympy_bela.core.evalf import (  # noqa: F401
    _evalf_with_bounded_error,
    as_mpmath,
    quad_to_mpmath,
)
from sympy_bela._sympy_bela.core.expr import N  # noqa: F401

for _name in ("bitcount", "fastlog", "complex_accuracy", "check_target"):
    globals()[_name] = _r._native_function(_name, sys.modules[__name__])

# SymPy's names for the evaluation constants and helpers.
INF = float("inf")
MINUS_INF = float("-inf")
DEFAULT_MAXPREC = 333
SYMPY_INTS = (int,)
pure_complex = _r._native_function("pure_complex", __import__("sys").modules[__name__])


class PrecisionExhausted(ArithmeticError):
    pass


class EvalfMixin:
    """Numerical evaluation, as SymPy's ``EvalfMixin``: a base of ``Expr``,
    ``Relational`` and ``Set``. The evaluation is Rust's."""

    __slots__ = ()

    def _to_mpmath(self, prec, allow_ints=True):
        return _ev._to_mpmath(self, prec, allow_ints)


# evalf: a shared native operation; n is its alias.
_r._native_install(EvalfMixin, "EvalfMixin")
EvalfMixin.n = EvalfMixin.evalf


# The core modules after this one, loaded in order before the names
# used from them are imported.
__import__("sympy_bela.core.expr")

import sys as _h4sys

from sympy_bela import _sympy_bela as _h4

evalf_integer = _h4._native_function("evalf_integer", _h4sys.modules[__name__])
evalf_rational = _h4._native_function("evalf_rational", _h4sys.modules[__name__])
evalf_float = _h4._native_function("evalf_float", _h4sys.modules[__name__])
del _h4, _h4sys

iszero = _r._native_function("iszero", __import__("sys").modules[__name__])

evalf_subs = _r._native_function("evalf_subs", __import__("sys").modules[__name__])

finalize_complex = _r._native_function(
    "finalize_complex", __import__("sys").modules[__name__]
)
chop_parts = _r._native_function("chop_parts", __import__("sys").modules[__name__])

check_convergence = _r._native_function(
    "check_convergence", __import__("sys").modules[__name__]
)


# Shared-table operations (scaffolded by just/native/new_op.py).
scaled_zero = _r._native_function("scaled_zero", sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
add_terms = _r._native_function("add_terms", sys.modules[__name__])


# Shared-table operations (scaffolded by just/native/new_op.py).
evalf = _r._native_function("evalf", sys.modules[__name__])
get_integer_part = _r._native_function("get_integer_part", sys.modules[__name__])
