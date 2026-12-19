"""``Q``, the namespace of the predicates (``Q.positive``, ``Q.eq``, ...),
as ``AssumptionKeys`` in ``sympy/assumptions/ask.py``.

Each predicate is made once, on first access, since handlers are
registered on the predicate objects. The SAT code reads the predicate
keys off this class, so it holds nothing else.
"""

from __future__ import annotations

from functools import wraps

__all__ = ["AssumptionKeys", "Q"]


def memoize_property(propfunc):
    """A property that caches its value in ``_<name>`` after the first
    evaluation."""
    attrname = "_" + propfunc.__name__
    sentinel = object()

    @wraps(propfunc)
    def accessor(self):
        val = getattr(self, attrname, sentinel)
        if val is sentinel:
            val = propfunc(self)
            setattr(self, attrname, val)
        return val

    return property(accessor)


class AssumptionKeys:
    """The container of the predicates, available as ``Q``.

    >>> from sympy_bela.sympy import Q
    >>> Q.prime
    Q.prime
    """

    # Only predicate keys here: the SAT solver reads them all.

    @memoize_property
    def hermitian(self):
        from .predicates.sets import HermitianPredicate

        return HermitianPredicate()

    @memoize_property
    def antihermitian(self):
        from .predicates.sets import AntihermitianPredicate

        return AntihermitianPredicate()

    @memoize_property
    def real(self):
        from .predicates.sets import RealPredicate

        return RealPredicate()

    @memoize_property
    def extended_real(self):
        from .predicates.sets import ExtendedRealPredicate

        return ExtendedRealPredicate()

    @memoize_property
    def imaginary(self):
        from .predicates.sets import ImaginaryPredicate

        return ImaginaryPredicate()

    @memoize_property
    def complex(self):
        from .predicates.sets import ComplexPredicate

        return ComplexPredicate()

    @memoize_property
    def algebraic(self):
        from .predicates.sets import AlgebraicPredicate

        return AlgebraicPredicate()

    @memoize_property
    def transcendental(self):
        from .predicates.sets import TranscendentalPredicate

        return TranscendentalPredicate()

    @memoize_property
    def integer(self):
        from .predicates.sets import IntegerPredicate

        return IntegerPredicate()

    @memoize_property
    def noninteger(self):
        from .predicates.sets import NonIntegerPredicate

        return NonIntegerPredicate()

    @memoize_property
    def rational(self):
        from .predicates.sets import RationalPredicate

        return RationalPredicate()

    @memoize_property
    def irrational(self):
        from .predicates.sets import IrrationalPredicate

        return IrrationalPredicate()

    @memoize_property
    def finite(self):
        from .predicates.calculus import FinitePredicate

        return FinitePredicate()

    @memoize_property
    def infinite(self):
        from .predicates.calculus import InfinitePredicate

        return InfinitePredicate()

    @memoize_property
    def positive_infinite(self):
        from .predicates.calculus import PositiveInfinitePredicate

        return PositiveInfinitePredicate()

    @memoize_property
    def negative_infinite(self):
        from .predicates.calculus import NegativeInfinitePredicate

        return NegativeInfinitePredicate()

    @memoize_property
    def positive(self):
        from .predicates.order import PositivePredicate

        return PositivePredicate()

    @memoize_property
    def negative(self):
        from .predicates.order import NegativePredicate

        return NegativePredicate()

    @memoize_property
    def zero(self):
        from .predicates.order import ZeroPredicate

        return ZeroPredicate()

    @memoize_property
    def extended_positive(self):
        from .predicates.order import ExtendedPositivePredicate

        return ExtendedPositivePredicate()

    @memoize_property
    def extended_negative(self):
        from .predicates.order import ExtendedNegativePredicate

        return ExtendedNegativePredicate()

    @memoize_property
    def nonzero(self):
        from .predicates.order import NonZeroPredicate

        return NonZeroPredicate()

    @memoize_property
    def nonpositive(self):
        from .predicates.order import NonPositivePredicate

        return NonPositivePredicate()

    @memoize_property
    def nonnegative(self):
        from .predicates.order import NonNegativePredicate

        return NonNegativePredicate()

    @memoize_property
    def extended_nonzero(self):
        from .predicates.order import ExtendedNonZeroPredicate

        return ExtendedNonZeroPredicate()

    @memoize_property
    def extended_nonpositive(self):
        from .predicates.order import ExtendedNonPositivePredicate

        return ExtendedNonPositivePredicate()

    @memoize_property
    def extended_nonnegative(self):
        from .predicates.order import ExtendedNonNegativePredicate

        return ExtendedNonNegativePredicate()

    @memoize_property
    def even(self):
        from .predicates.ntheory import EvenPredicate

        return EvenPredicate()

    @memoize_property
    def odd(self):
        from .predicates.ntheory import OddPredicate

        return OddPredicate()

    @memoize_property
    def prime(self):
        from .predicates.ntheory import PrimePredicate

        return PrimePredicate()

    @memoize_property
    def composite(self):
        from .predicates.ntheory import CompositePredicate

        return CompositePredicate()

    @memoize_property
    def commutative(self):
        from .predicates.common import CommutativePredicate

        return CommutativePredicate()

    @memoize_property
    def is_true(self):
        from .predicates.common import IsTruePredicate

        return IsTruePredicate()

    @memoize_property
    def symmetric(self):
        from .predicates.matrices import SymmetricPredicate

        return SymmetricPredicate()

    @memoize_property
    def invertible(self):
        from .predicates.matrices import InvertiblePredicate

        return InvertiblePredicate()

    @memoize_property
    def orthogonal(self):
        from .predicates.matrices import OrthogonalPredicate

        return OrthogonalPredicate()

    @memoize_property
    def unitary(self):
        from .predicates.matrices import UnitaryPredicate

        return UnitaryPredicate()

    @memoize_property
    def positive_definite(self):
        from .predicates.matrices import PositiveDefinitePredicate

        return PositiveDefinitePredicate()

    @memoize_property
    def upper_triangular(self):
        from .predicates.matrices import UpperTriangularPredicate

        return UpperTriangularPredicate()

    @memoize_property
    def lower_triangular(self):
        from .predicates.matrices import LowerTriangularPredicate

        return LowerTriangularPredicate()

    @memoize_property
    def diagonal(self):
        from .predicates.matrices import DiagonalPredicate

        return DiagonalPredicate()

    @memoize_property
    def fullrank(self):
        from .predicates.matrices import FullRankPredicate

        return FullRankPredicate()

    @memoize_property
    def square(self):
        from .predicates.matrices import SquarePredicate

        return SquarePredicate()

    @memoize_property
    def integer_elements(self):
        from .predicates.matrices import IntegerElementsPredicate

        return IntegerElementsPredicate()

    @memoize_property
    def real_elements(self):
        from .predicates.matrices import RealElementsPredicate

        return RealElementsPredicate()

    @memoize_property
    def complex_elements(self):
        from .predicates.matrices import ComplexElementsPredicate

        return ComplexElementsPredicate()

    @memoize_property
    def singular(self):
        from .predicates.matrices import SingularPredicate

        return SingularPredicate()

    @memoize_property
    def normal(self):
        from .predicates.matrices import NormalPredicate

        return NormalPredicate()

    @memoize_property
    def triangular(self):
        from .predicates.matrices import TriangularPredicate

        return TriangularPredicate()

    @memoize_property
    def unit_triangular(self):
        from .predicates.matrices import UnitTriangularPredicate

        return UnitTriangularPredicate()

    @memoize_property
    def eq(self):
        from .relation.equality import EqualityPredicate

        return EqualityPredicate()

    @memoize_property
    def ne(self):
        from .relation.equality import UnequalityPredicate

        return UnequalityPredicate()

    @memoize_property
    def gt(self):
        from .relation.equality import StrictGreaterThanPredicate

        return StrictGreaterThanPredicate()

    @memoize_property
    def ge(self):
        from .relation.equality import GreaterThanPredicate

        return GreaterThanPredicate()

    @memoize_property
    def lt(self):
        from .relation.equality import StrictLessThanPredicate

        return StrictLessThanPredicate()

    @memoize_property
    def le(self):
        from .relation.equality import LessThanPredicate

        return LessThanPredicate()


Q = AssumptionKeys()
