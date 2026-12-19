"""Predicates about finiteness: ``Q.finite``, ``Q.infinite``,
``Q.positive_infinite`` and ``Q.negative_infinite``."""

from __future__ import annotations

from sympy_bela.multipledispatch import Dispatcher

from ..assume import Predicate

__all__ = [
    "FinitePredicate",
    "InfinitePredicate",
    "NegativeInfinitePredicate",
    "PositiveInfinitePredicate",
]


class FinitePredicate(Predicate):
    """Finite number predicate: ``Q.finite(x)`` is true if ``x`` is a
    number but neither infinite nor ``nan``.

    >>> from sympy_bela.sympy import Q, ask, S, oo
    >>> ask(Q.finite(S.One))
    True
    >>> ask(Q.finite(oo))
    False
    """

    name = "finite"
    handler = Dispatcher(
        "FiniteHandler",
        doc="Handler for Q.finite. Test that an expression is bounded respect to all its variables.",
    )


class InfinitePredicate(Predicate):
    """Infinite number predicate: ``Q.infinite(x)`` is true iff the
    absolute value of ``x`` is infinity.
    """

    name = "infinite"
    handler = Dispatcher(
        "InfiniteHandler",
        doc="Handler for Q.infinite key.",
    )


class PositiveInfinitePredicate(Predicate):
    """Positive infinity predicate: ``Q.positive_infinite(x)`` is true
    iff ``x`` is positive infinity ``oo``.
    """

    name = "positive_infinite"
    handler = Dispatcher("PositiveInfiniteHandler")


class NegativeInfinitePredicate(Predicate):
    """Negative infinity predicate: ``Q.negative_infinite(x)`` is true
    iff ``x`` is negative infinity ``-oo``.
    """

    name = "negative_infinite"
    handler = Dispatcher("NegativeInfiniteHandler")
