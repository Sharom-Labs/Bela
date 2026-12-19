"""Order predicates: the sign of an expression, finite (``Q.positive``,
...) or extended (``Q.extended_positive``, ...)."""

from __future__ import annotations

from sympy_bela.multipledispatch import Dispatcher

from ..assume import Predicate

__all__ = [
    "ExtendedNegativePredicate",
    "ExtendedNonNegativePredicate",
    "ExtendedNonPositivePredicate",
    "ExtendedNonZeroPredicate",
    "ExtendedPositivePredicate",
    "NegativePredicate",
    "NonNegativePredicate",
    "NonPositivePredicate",
    "NonZeroPredicate",
    "PositivePredicate",
    "ZeroPredicate",
]


class NegativePredicate(Predicate):
    """Negative number predicate: ``Q.negative(x)`` is true iff ``x`` is a
    real number and ``x < 0``.

    >>> from sympy_bela.sympy import Q, ask, symbols, I
    >>> x = symbols('x')
    >>> ask(Q.negative(x), Q.real(x) & ~Q.positive(x) & ~Q.zero(x))
    True
    >>> ask(Q.negative(-I))
    False
    """

    name = "negative"
    handler = Dispatcher(
        "NegativeHandler",
        doc="Handler for Q.negative. Test that an expression is strictly less than zero.",
    )


class NonNegativePredicate(Predicate):
    """Nonnegative real number predicate: ``ask(Q.nonnegative(x))`` is
    true iff ``x`` is real and not negative.

    >>> from sympy_bela.sympy import Q, ask, I
    >>> ask(Q.nonnegative(1))
    True
    >>> ask(Q.nonnegative(I))
    False
    """

    name = "nonnegative"
    handler = Dispatcher(
        "NonNegativeHandler",
        doc="Handler for Q.nonnegative.",
    )


class NonZeroPredicate(Predicate):
    """Nonzero real number predicate: ``ask(Q.nonzero(x))`` is true iff
    ``x`` is real and not zero.

    >>> from sympy_bela.sympy import Q, ask, I, oo
    >>> ask(Q.nonzero(I))
    False
    >>> ask(Q.nonzero(oo))
    False
    """

    name = "nonzero"
    handler = Dispatcher(
        "NonZeroHandler",
        doc="Handler for key 'nonzero'. Test that an expression is not identically zero.",
    )


class ZeroPredicate(Predicate):
    """Zero number predicate: ``ask(Q.zero(x))`` is true iff ``x`` is
    zero.

    >>> from sympy_bela.sympy import ask, Q, oo
    >>> ask(Q.zero(0))
    True
    >>> ask(Q.zero(1/oo))
    True
    """

    name = "zero"
    handler = Dispatcher(
        "ZeroHandler",
        doc="Handler for key 'zero'.",
    )


class NonPositivePredicate(Predicate):
    """Nonpositive real number predicate: ``ask(Q.nonpositive(x))`` is
    true iff ``x`` is real and not positive.

    >>> from sympy_bela.sympy import Q, ask, I
    >>> ask(Q.nonpositive(-1))
    True
    >>> ask(Q.nonpositive(I))
    False
    """

    name = "nonpositive"
    handler = Dispatcher(
        "NonPositiveHandler",
        doc="Handler for key 'nonpositive'.",
    )


class PositivePredicate(Predicate):
    """Positive real number predicate: ``Q.positive(x)`` is true iff ``x``
    is real and ``x > 0``.

    >>> from sympy_bela.sympy import Q, ask, symbols, I
    >>> x = symbols('x')
    >>> ask(Q.positive(x), Q.real(x) & ~Q.negative(x) & ~Q.zero(x))
    True
    >>> ask(Q.positive(1))
    True
    >>> ask(Q.positive(I))
    False
    """

    name = "positive"
    handler = Dispatcher(
        "PositiveHandler",
        doc="Handler for key 'positive'. Test that an expression is strictly greater than zero.",
    )


class ExtendedPositivePredicate(Predicate):
    """Positive extended real number predicate: ``Q.extended_positive(x)``
    is true iff ``x`` is in ``(0, oo]``.
    """

    name = "extended_positive"
    handler = Dispatcher("ExtendedPositiveHandler")


class ExtendedNegativePredicate(Predicate):
    """Negative extended real number predicate: ``Q.extended_negative(x)``
    is true iff ``x`` is in ``[-oo, 0)``.
    """

    name = "extended_negative"
    handler = Dispatcher("ExtendedNegativeHandler")


class ExtendedNonZeroPredicate(Predicate):
    """Nonzero extended real number predicate: ``Q.extended_nonzero(x)``
    is true iff ``x`` is extended real and not zero.
    """

    name = "extended_nonzero"
    handler = Dispatcher("ExtendedNonZeroHandler")


class ExtendedNonPositivePredicate(Predicate):
    """Nonpositive extended real number predicate:
    ``Q.extended_nonpositive(x)`` is true iff ``x`` is in ``[-oo, 0]``.
    """

    name = "extended_nonpositive"
    handler = Dispatcher("ExtendedNonPositiveHandler")


class ExtendedNonNegativePredicate(Predicate):
    """Nonnegative extended real number predicate:
    ``Q.extended_nonnegative(x)`` is true iff ``x`` is in ``[0, oo]``.
    """

    name = "extended_nonnegative"
    handler = Dispatcher("ExtendedNonNegativeHandler")
