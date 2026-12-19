"""Matrix predicates: ``Q.square``, ``Q.symmetric``, ``Q.invertible``,
``Q.orthogonal``, ..."""

from __future__ import annotations

from sympy_bela.multipledispatch import Dispatcher

from ..assume import Predicate

__all__ = [
    "ComplexElementsPredicate",
    "DiagonalPredicate",
    "FullRankPredicate",
    "IntegerElementsPredicate",
    "InvertiblePredicate",
    "LowerTriangularPredicate",
    "NormalPredicate",
    "OrthogonalPredicate",
    "PositiveDefinitePredicate",
    "RealElementsPredicate",
    "SingularPredicate",
    "SquarePredicate",
    "SymmetricPredicate",
    "TriangularPredicate",
    "UnitTriangularPredicate",
    "UnitaryPredicate",
    "UpperTriangularPredicate",
]


class SquarePredicate(Predicate):
    """Square matrix predicate: ``Q.square(x)`` is true iff ``x`` is a
    square matrix.
    """

    name = "square"
    handler = Dispatcher(
        "SquareHandler",
        doc="Handler for Q.square.",
    )


class SymmetricPredicate(Predicate):
    """Symmetric matrix predicate: a square matrix equal to its transpose."""

    name = "symmetric"
    handler = Dispatcher(
        "SymmetricHandler",
        doc="Handler for Q.symmetric.",
    )


class InvertiblePredicate(Predicate):
    """Invertible matrix predicate."""

    name = "invertible"
    handler = Dispatcher(
        "InvertibleHandler",
        doc="Handler for Q.invertible.",
    )


class OrthogonalPredicate(Predicate):
    """Orthogonal matrix predicate: a square matrix whose transpose is its
    inverse.
    """

    name = "orthogonal"
    handler = Dispatcher(
        "OrthogonalHandler",
        doc="Handler for key 'orthogonal'.",
    )


class UnitaryPredicate(Predicate):
    """Unitary matrix predicate: a square matrix whose conjugate transpose
    is its inverse.
    """

    name = "unitary"
    handler = Dispatcher(
        "UnitaryHandler",
        doc="Handler for key 'unitary'.",
    )


class FullRankPredicate(Predicate):
    """Fullrank matrix predicate: linearly independent rows or columns."""

    name = "fullrank"
    handler = Dispatcher(
        "FullRankHandler",
        doc="Handler for key 'fullrank'.",
    )


class PositiveDefinitePredicate(Predicate):
    """Positive definite matrix predicate."""

    name = "positive_definite"
    handler = Dispatcher(
        "PositiveDefiniteHandler",
        doc="Handler for key 'positive_definite'.",
    )


class UpperTriangularPredicate(Predicate):
    """Upper triangular matrix predicate."""

    name = "upper_triangular"
    handler = Dispatcher(
        "UpperTriangularHandler",
        doc="Handler for key 'upper_triangular'.",
    )


class LowerTriangularPredicate(Predicate):
    """Lower triangular matrix predicate."""

    name = "lower_triangular"
    handler = Dispatcher(
        "LowerTriangularHandler",
        doc="Handler for key 'lower_triangular'.",
    )


class DiagonalPredicate(Predicate):
    """Diagonal matrix predicate."""

    name = "diagonal"
    handler = Dispatcher(
        "DiagonalHandler",
        doc="Handler for key 'diagonal'.",
    )


class IntegerElementsPredicate(Predicate):
    """Integer elements matrix predicate."""

    name = "integer_elements"
    handler = Dispatcher(
        "IntegerElementsHandler",
        doc="Handler for key 'integer_elements'.",
    )


class RealElementsPredicate(Predicate):
    """Real elements matrix predicate."""

    name = "real_elements"
    handler = Dispatcher(
        "RealElementsHandler",
        doc="Handler for key 'real_elements'.",
    )


class ComplexElementsPredicate(Predicate):
    """Complex elements matrix predicate."""

    name = "complex_elements"
    handler = Dispatcher(
        "ComplexElementsHandler",
        doc="Handler for key 'complex_elements'.",
    )


class SingularPredicate(Predicate):
    """Singular matrix predicate: the determinant is 0."""

    name = "singular"
    handler = Dispatcher(
        "SingularHandler",
        doc="Predicate fore key 'singular'.",
    )


class NormalPredicate(Predicate):
    """Normal matrix predicate: commutes with its conjugate transpose."""

    name = "normal"
    handler = Dispatcher(
        "NormalHandler",
        doc="Predicate fore key 'normal'.",
    )


class TriangularPredicate(Predicate):
    """Triangular matrix predicate: upper or lower triangular."""

    name = "triangular"
    handler = Dispatcher(
        "TriangularHandler",
        doc="Predicate fore key 'triangular'.",
    )


class UnitTriangularPredicate(Predicate):
    """Unit triangular matrix predicate."""

    name = "unit_triangular"
    handler = Dispatcher(
        "UnitTriangularHandler",
        doc="Predicate fore key 'unit_triangular'.",
    )
