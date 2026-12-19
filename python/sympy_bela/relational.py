"""The three-valued comparisons of ``sympy.core.relational``: ``is_eq``,
``is_neq``, ``is_gt``, ``is_ge``, ``is_lt`` and ``is_le``, computed in
Rust, optionally under new-style assumptions."""

from __future__ import annotations

import sympy_bela._sympy_bela as _r
from sympy_bela._sympy_bela.core.relational import _user_relation
from sympy_bela.core.sympify import _sympify

__all__ = ["is_eq", "is_ge", "is_gt", "is_le", "is_lt", "is_neq"]


def _compare(ge, lhs, rhs, assumptions):
    from sympy_bela.assumptions.assume import global_assumptions

    lhs, rhs = _sympify(lhs), _sympify(rhs)
    r = _user_relation(ge, lhs, rhs)
    if r is not None:
        return r
    a = None if assumptions is None else _sympify(assumptions)
    return _r._compare_assuming(
        ge, lhs, rhs, a, [_sympify(x) for x in global_assumptions]
    )


def _not(v):
    return None if v is None else not v


def is_ge(lhs, rhs, assumptions=None):
    """Whether ``lhs >= rhs``: True, False, or None when that is not known.

    >>> from sympy_bela import Q, Symbol
    >>> from sympy_bela.relational import is_ge
    >>> x = Symbol('x')
    >>> print(is_ge(x, 0))
    None
    >>> is_ge(x, 0, Q.positive(x))
    True
    """
    return _compare(True, lhs, rhs, assumptions)


def is_le(lhs, rhs, assumptions=None):
    """Whether ``lhs <= rhs``."""
    return _compare(True, rhs, lhs, assumptions)


def is_gt(lhs, rhs, assumptions=None):
    """Whether ``lhs > rhs``."""
    return _not(_compare(True, rhs, lhs, assumptions))


def is_lt(lhs, rhs, assumptions=None):
    """Whether ``lhs < rhs``."""
    return _not(_compare(True, lhs, rhs, assumptions))


def is_eq(lhs, rhs, assumptions=None):
    """Whether ``lhs == rhs`` mathematically: True, False, or None when
    that is not known.

    >>> from sympy_bela import Q, Symbol
    >>> from sympy_bela.relational import is_eq
    >>> x = Symbol('x')
    >>> print(is_eq(x, 0))
    None
    >>> is_eq(x, 0, Q.zero(x))
    True
    """
    return _compare(False, lhs, rhs, assumptions)


def is_neq(lhs, rhs, assumptions=None):
    """Whether ``lhs != rhs``."""
    return _not(_compare(False, lhs, rhs, assumptions))
