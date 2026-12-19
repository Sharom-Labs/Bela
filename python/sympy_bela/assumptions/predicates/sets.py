"""Predicates about number sets: ``Q.integer``, ``Q.rational``,
``Q.real``, ``Q.complex``, ``Q.algebraic``, ..."""

from __future__ import annotations

from sympy_bela.multipledispatch import Dispatcher

from ..assume import Predicate

__all__ = [
    "AlgebraicPredicate",
    "AntihermitianPredicate",
    "ComplexPredicate",
    "ExtendedRealPredicate",
    "HermitianPredicate",
    "ImaginaryPredicate",
    "IntegerPredicate",
    "IrrationalPredicate",
    "NonIntegerPredicate",
    "RationalPredicate",
    "RealPredicate",
    "TranscendentalPredicate",
]


class IntegerPredicate(Predicate):
    """Integer predicate: ``Q.integer(x)`` is true iff ``x`` belongs to the
    set of integer numbers.

    >>> from sympy_bela.sympy import Q, ask, S
    >>> ask(Q.integer(5))
    True
    >>> ask(Q.integer(S(1)/2))
    False
    """

    name = "integer"
    handler = Dispatcher(
        "IntegerHandler",
        doc="Handler for Q.integer.\n\nTest that an expression belongs to the field of integer numbers.",
    )


class NonIntegerPredicate(Predicate):
    """Non-integer extended real predicate."""

    name = "noninteger"
    handler = Dispatcher(
        "NonIntegerHandler",
        doc="Handler for Q.noninteger.\n\nTest that an expression is a non-integer extended real number.",
    )


class RationalPredicate(Predicate):
    """Rational number predicate: ``Q.rational(x)`` is true iff ``x``
    belongs to the set of rational numbers.

    >>> from sympy_bela.sympy import ask, Q, pi, S
    >>> ask(Q.rational(S(1)/2))
    True
    >>> ask(Q.rational(pi))
    False
    """

    name = "rational"
    handler = Dispatcher(
        "RationalHandler",
        doc="Handler for Q.rational.\n\nTest that an expression belongs to the field of rational numbers.",
    )


class IrrationalPredicate(Predicate):
    """Irrational number predicate: ``Q.irrational(x)`` is true iff ``x``
    is a real number that is not a ratio of integers.

    >>> from sympy_bela.sympy import ask, Q, pi, I
    >>> ask(Q.irrational(0))
    False
    >>> ask(Q.irrational(pi))
    True
    >>> ask(Q.irrational(I))
    False
    """

    name = "irrational"
    handler = Dispatcher(
        "IrrationalHandler",
        doc="Handler for Q.irrational.\n\nTest that an expression is irrational numbers.",
    )


class RealPredicate(Predicate):
    """Real number predicate: ``Q.real(x)`` is true iff ``x`` is a real
    number, that is in ``(-oo, oo)``.

    >>> from sympy_bela.sympy import Q, ask, symbols
    >>> x = symbols('x')
    >>> ask(Q.real(x), Q.positive(x))
    True
    >>> ask(Q.real(0))
    True
    """

    name = "real"
    handler = Dispatcher(
        "RealHandler",
        doc="Handler for Q.real.\n\nTest that an expression belongs to the field of real numbers.",
    )


class ExtendedRealPredicate(Predicate):
    """Extended real predicate: ``Q.extended_real(x)`` is true iff ``x`` is
    a real number or ``{-oo, oo}``.

    >>> from sympy_bela.sympy import ask, Q, oo, I
    >>> ask(Q.extended_real(1))
    True
    >>> ask(Q.extended_real(I))
    False
    >>> ask(Q.extended_real(oo))
    True
    """

    name = "extended_real"
    handler = Dispatcher(
        "ExtendedRealHandler",
        doc="Handler for Q.extended_real.\n\nTest that an expression belongs to the field of extended real\nnumbers, that is real numbers union {Infinity, -Infinity}.",
    )


class HermitianPredicate(Predicate):
    """Hermitian predicate: ``ask(Q.hermitian(x))`` is true iff ``x``
    belongs to the set of Hermitian operators.
    """

    name = "hermitian"
    handler = Dispatcher(
        "HermitianHandler",
        doc="Handler for Q.hermitian.\n\nTest that an expression belongs to the field of Hermitian operators.",
    )


class ComplexPredicate(Predicate):
    """Complex number predicate: ``Q.complex(x)`` is true iff ``x`` belongs
    to the set of complex numbers (which are all finite).

    >>> from sympy_bela.sympy import Q, ask, I, oo
    >>> ask(Q.complex(2 + 3*I))
    True
    >>> ask(Q.complex(oo))
    False
    """

    name = "complex"
    handler = Dispatcher(
        "ComplexHandler",
        doc="Handler for Q.complex.\n\nTest that an expression belongs to the field of complex numbers.",
    )


class ImaginaryPredicate(Predicate):
    """Imaginary number predicate: ``Q.imaginary(x)`` is true iff ``x`` is a
    nonzero real number times the imaginary unit ``I``.

    >>> from sympy_bela.sympy import ask, Q, I
    >>> ask(Q.imaginary(3*I))
    True
    >>> ask(Q.imaginary(2 + 3*I))
    False
    >>> ask(Q.imaginary(0))
    False
    """

    name = "imaginary"
    handler = Dispatcher(
        "ImaginaryHandler",
        doc="Handler for Q.imaginary.\n\nTest that an expression belongs to the field of imaginary numbers,\nthat is, numbers in the form x*I, where x is real.",
    )


class AntihermitianPredicate(Predicate):
    """Antihermitian predicate: ``ask(Q.antihermitian(x))`` is true iff
    ``x`` is ``y*I`` for a Hermitian operator ``y``.
    """

    name = "antihermitian"
    handler = Dispatcher(
        "AntiHermitianHandler",
        doc="Handler for Q.antihermitian.\n\nTest that an expression belongs to the field of anti-Hermitian\noperators, that is, operators in the form x*I, where x is Hermitian.",
    )


class AlgebraicPredicate(Predicate):
    """Algebraic number predicate: ``Q.algebraic(x)`` is true iff ``x`` is a
    root of a nonzero polynomial with rational coefficients.

    >>> from sympy_bela.sympy import ask, Q, sqrt, I, pi
    >>> ask(Q.algebraic(sqrt(2)))
    True
    >>> ask(Q.algebraic(I))
    True
    >>> ask(Q.algebraic(pi))
    False
    """

    name = "algebraic"
    # As in SymPy, this is not ``handler``: the metaclass gives the class
    # its own empty ``handler``, where the handlers are registered.
    AlgebraicHandler = Dispatcher(
        "AlgebraicHandler",
        doc="Handler for Q.algebraic key.",
    )


class TranscendentalPredicate(Predicate):
    """Transcendental number predicate: ``Q.transcendental(x)`` is true iff
    ``x`` is a complex number that is not algebraic.
    """

    name = "transcendental"
    handler = Dispatcher(
        "Transcendental",
        doc="Handler for Q.transcendental key.",
    )
