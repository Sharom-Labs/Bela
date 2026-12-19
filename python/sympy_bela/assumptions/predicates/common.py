"""Common predicates: ``Q.commutative`` and ``Q.is_true``."""

from __future__ import annotations

from sympy_bela.multipledispatch import Dispatcher

from ..assume import Predicate

__all__ = ["CommutativePredicate", "IsTruePredicate"]


class CommutativePredicate(Predicate):
    """Commutative predicate: ``ask(Q.commutative(x))`` is true iff ``x``
    commutes with any other object under multiplication.
    """

    name = "commutative"
    handler = Dispatcher(
        "CommutativeHandler",
        doc="Handler for key 'commutative'.",
    )


class IsTruePredicate(Predicate):
    """Generic predicate: ``ask(Q.is_true(x))`` is true iff ``x`` is true.
    Relationals become the binary predicates, and an applied predicate is
    not wrapped.

    >>> from sympy_bela.sympy import ask, Q
    >>> from sympy_bela.abc import x, y
    >>> ask(Q.is_true(True))
    True
    >>> Q.is_true(Q.even(x))
    Q.even(x)
    >>> Q.is_true(x > y)
    Q.gt(x, y)
    """

    name = "is_true"
    handler = Dispatcher(
        "IsTrueHandler",
        doc="Wrapper allowing to query the truth value of a boolean expression.",
    )


def __getattr__(name):
    # SymPy's relational-class to predicate table (Q needs this module).
    if name == "binrelpreds":
        from sympy_bela.assumptions.ask import Q
        from sympy_bela.core.relational import Eq, Ge, Gt, Le, Lt, Ne

        return {Eq: Q.eq, Ne: Q.ne, Gt: Q.gt, Lt: Q.lt, Ge: Q.ge, Le: Q.le}
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}")
