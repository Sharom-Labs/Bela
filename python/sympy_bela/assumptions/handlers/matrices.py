"""``sympy.assumptions.handlers.matrices``: the handlers of the matrix
predicates, which are in Rust (``bela_assumptions::handlers``).
This module holds the predicate classes, as SymPy's does."""

import sys

import sympy_bela._sympy_bela as _r

from ..predicates.matrices import (
    ComplexElementsPredicate,
    DiagonalPredicate,
    FullRankPredicate,
    IntegerElementsPredicate,
    InvertiblePredicate,
    LowerTriangularPredicate,
    NormalPredicate,  # noqa: F401
    OrthogonalPredicate,
    PositiveDefinitePredicate,
    RealElementsPredicate,
    SingularPredicate,  # noqa: F401
    SquarePredicate,
    SymmetricPredicate,
    TriangularPredicate,  # noqa: F401
    UnitaryPredicate,
    UnitTriangularPredicate,  # noqa: F401
    UpperTriangularPredicate,
)

__all__ = [
    "BM_elements",
    "ComplexElementsPredicate",
    "DiagonalPredicate",
    "FullRankPredicate",
    "IntegerElementsPredicate",
    "InvertiblePredicate",
    "LowerTriangularPredicate",
    "MS_elements",
    "MatMul_elements",
    "OrthogonalPredicate",
    "PositiveDefinitePredicate",
    "RealElementsPredicate",
    "SquarePredicate",
    "SymmetricPredicate",
    "UnitaryPredicate",
    "UpperTriangularPredicate",
]

BM_elements = _r._native_function("BM_elements", sys.modules[__name__])
MS_elements = _r._native_function("MS_elements", sys.modules[__name__])
MatMul_elements = _r._native_function("MatMul_elements", sys.modules[__name__])
