"""Number-theoretic predicates: ``Q.prime``, ``Q.composite``, ``Q.even``
and ``Q.odd``."""

from __future__ import annotations

from sympy_bela.multipledispatch import Dispatcher

from ..assume import Predicate

__all__ = ["CompositePredicate", "EvenPredicate", "OddPredicate", "PrimePredicate"]


class PrimePredicate(Predicate):
    """Prime number predicate: ``ask(Q.prime(x))`` is true iff ``x`` is a
    natural number greater than 1 with no positive divisors other than 1
    and itself.

    >>> from sympy_bela.sympy import Q, ask
    >>> ask(Q.prime(7))
    True
    >>> ask(Q.prime(4))
    False
    """

    name = "prime"
    handler = Dispatcher(
        "PrimeHandler",
        doc="Handler for key 'prime'. Test that an expression represents a prime number. When the expression is an exact number, the result (when True) is subject to the limitations of isprime() which is used to return the result.",
    )


class CompositePredicate(Predicate):
    """Composite number predicate: ``ask(Q.composite(x))`` is true iff
    ``x`` is a positive integer with a positive divisor other than 1 and
    itself.

    >>> from sympy_bela.sympy import Q, ask
    >>> ask(Q.composite(0))
    False
    >>> ask(Q.composite(6))
    True
    """

    name = "composite"
    handler = Dispatcher(
        "CompositeHandler",
        doc="Handler for key 'composite'.",
    )


class EvenPredicate(Predicate):
    """Even number predicate: ``ask(Q.even(x))`` is true iff ``x`` belongs
    to the set of even integers.

    >>> from sympy_bela.sympy import Q, ask, pi
    >>> ask(Q.even(0))
    True
    >>> ask(Q.even(pi))
    False
    """

    name = "even"
    handler = Dispatcher(
        "EvenHandler",
        doc="Handler for key 'even'.",
    )


class OddPredicate(Predicate):
    """Odd number predicate: ``ask(Q.odd(x))`` is true iff ``x`` belongs
    to the set of odd numbers.

    >>> from sympy_bela.sympy import Q, ask
    >>> ask(Q.odd(0))
    False
    >>> ask(Q.odd(3))
    True
    """

    name = "odd"
    handler = Dispatcher(
        "OddHandler",
        doc="Handler for key 'odd'. Test that an expression represents an odd number.",
    )
