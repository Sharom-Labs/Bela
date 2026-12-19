"""Recurrences, generating functions and closed forms guessed from sequences."""

import sys as _sys

from sympy_bela import _sympy_bela as _r
from sympy_bela.concrete.products import Product as Product  # noqa: PLC0414
from sympy_bela.concrete.products import product as product  # noqa: PLC0414
from sympy_bela.core import Integer as Integer  # noqa: PLC0414
from sympy_bela.core import Rational as Rational  # noqa: PLC0414
from sympy_bela.core import sympify as sympify  # noqa: PLC0414
from sympy_bela.core.symbol import Symbol
from sympy_bela.core.symbol import symbols as symbols  # noqa: PLC0414
from sympy_bela.functions.elementary.exponential import exp as exp  # noqa: PLC0414
from sympy_bela.integrals import integrate as integrate  # noqa: PLC0414
from sympy_bela.polys.polyfuncs import rational_interpolate as rinterp  # noqa: F401
from sympy_bela.simplify.radsimp import denom as denom  # noqa: PLC0414

__all__ = [
    "find_simple_recurrence",
    "find_simple_recurrence_vector",
    "guess",
    "guess_generating_function",
    "guess_generating_function_rational",
    "rationalize",
]

_default_x = Symbol("x")
_default_types = ["all"]

rationalize = _r._native_function("rationalize", _sys.modules[__name__])
find_simple_recurrence_vector = _r._native_function(
    "find_simple_recurrence_vector", _sys.modules[__name__]
)
guess_generating_function_rational = _r._native_function(
    "guess_generating_function_rational", _sys.modules[__name__]
)
find_simple_recurrence = _r._native_function(
    "find_simple_recurrence", _sys.modules[__name__]
)
guess_generating_function = _r._native_function(
    "guess_generating_function", _sys.modules[__name__]
)

guess = _r._native_function("guess", _sys.modules[__name__])
