"""``sympy.assumptions.wrapper``: old-style queries (``is_positive``,
...) answered under new-style assumptions.

``AssumptionsWrapper(expr, assumptions)`` is a ``Basic`` whose
``_eval_is_<fact>`` hooks ask Rust for the fact under the assumptions.

>>> from sympy_bela.sympy import Q, Symbol
>>> from sympy_bela.assumptions.wrapper import AssumptionsWrapper
>>> x = Symbol('x')
>>> AssumptionsWrapper(x, Q.positive(x)).is_positive
True
"""

from __future__ import annotations

import sys as _sys

import sympy_bela._sympy_bela as _r
from sympy_bela.assumptions import Q as Q  # noqa: PLC0414 - live source global
from sympy_bela.assumptions import ask as ask  # noqa: PLC0414 - live source global
from sympy_bela.core import Basic
from sympy_bela.core.sympify import _sympify

__all__ = [
    "AssumptionsWrapper",
    "is_extended_nonnegative",
    "is_extended_real",
    "is_infinite",
]


def _global():
    from .assume import global_assumptions

    return [_sympify(a) for a in global_assumptions]


make_eval_method = _r._native_function(
    "assumptions.make_eval_method", _sys.modules[__name__]
)


class AssumptionsWrapper(Basic):
    """``expr`` with the old-style queries answered under ``assumptions``
    (``expr`` itself when there are none).

    >>> from sympy_bela.sympy import Q, Symbol
    >>> from sympy_bela.assumptions.wrapper import AssumptionsWrapper
    >>> y = Symbol('y')
    >>> print(AssumptionsWrapper(y).is_positive)
    None
    >>> AssumptionsWrapper(y, Q.positive(y)).is_positive
    True
    """

    def __new__(cls, expr, assumptions=None):
        if assumptions is None:
            return expr
        obj = super().__new__(cls, expr, _sympify(assumptions))
        obj.expr = expr
        obj.assumptions = assumptions
        return obj

    _eval_is_algebraic = make_eval_method("algebraic")
    _eval_is_antihermitian = make_eval_method("antihermitian")
    _eval_is_commutative = make_eval_method("commutative")
    _eval_is_complex = make_eval_method("complex")
    _eval_is_composite = make_eval_method("composite")
    _eval_is_even = make_eval_method("even")
    _eval_is_extended_negative = make_eval_method("extended_negative")
    _eval_is_extended_nonnegative = make_eval_method("extended_nonnegative")
    _eval_is_extended_nonpositive = make_eval_method("extended_nonpositive")
    _eval_is_extended_nonzero = make_eval_method("extended_nonzero")
    _eval_is_extended_positive = make_eval_method("extended_positive")
    _eval_is_extended_real = make_eval_method("extended_real")
    _eval_is_finite = make_eval_method("finite")
    _eval_is_hermitian = make_eval_method("hermitian")
    _eval_is_imaginary = make_eval_method("imaginary")
    _eval_is_infinite = make_eval_method("infinite")
    _eval_is_integer = make_eval_method("integer")
    _eval_is_irrational = make_eval_method("irrational")
    _eval_is_negative = make_eval_method("negative")
    _eval_is_noninteger = make_eval_method("noninteger")
    _eval_is_nonnegative = make_eval_method("nonnegative")
    _eval_is_nonpositive = make_eval_method("nonpositive")
    _eval_is_nonzero = make_eval_method("nonzero")
    _eval_is_odd = make_eval_method("odd")
    _eval_is_polar = make_eval_method("polar")
    _eval_is_positive = make_eval_method("positive")
    _eval_is_prime = make_eval_method("prime")
    _eval_is_rational = make_eval_method("rational")
    _eval_is_real = make_eval_method("real")
    _eval_is_transcendental = make_eval_method("transcendental")
    _eval_is_zero = make_eval_method("zero")


def _ask(prop, assumptions):
    from .ask import ask

    return ask(prop, assumptions)


# one shot functions which are faster than AssumptionsWrapper


import sys as _speed7_sys

is_infinite = _r._native_function("is_infinite", _speed7_sys.modules[__name__])
is_extended_real = _r._native_function(
    "is_extended_real", _speed7_sys.modules[__name__]
)
is_extended_nonnegative = _r._native_function(
    "is_extended_nonnegative", _speed7_sys.modules[__name__]
)
