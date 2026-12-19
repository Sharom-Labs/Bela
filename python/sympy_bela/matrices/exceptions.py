"""The matrix exceptions (``sympy.matrices.exceptions``)."""

__all__ = [
    "MatrixError",
    "NonInvertibleMatrixError",
    "NonPositiveDefiniteMatrixError",
    "NonSquareMatrixError",
    "ShapeError",
]


class MatrixError(Exception):
    pass


class ShapeError(ValueError, MatrixError):
    """Wrong matrix shape"""


class NonSquareMatrixError(ShapeError):
    pass


class NonInvertibleMatrixError(ValueError, MatrixError):
    """The matrix in not invertible (division by multidimensional zero error)."""


class DMNonSquareMatrixError(Exception):
    """SymPy's ``DMNonSquareMatrixError`` (from ``DomainMatrix``)."""


class NonPositiveDefiniteMatrixError(ValueError, MatrixError):
    """The matrix is not a positive-definite matrix."""
