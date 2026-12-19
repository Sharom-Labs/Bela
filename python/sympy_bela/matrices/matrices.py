"""The deprecated matrix mixins of ``sympy.matrices.matrices``
(``MatrixDeterminant`` ... ``MatrixDeprecated``); see ``common``.

The glue follows SymPy 1.14's ``sympy/matrices/matrices.py``, Copyright (c)
SymPy Development Team, BSD-3-Clause.
"""

from __future__ import annotations

from sympy_bela import _sympy_bela as _r
from sympy_bela.matrices.common import MatrixCommon
from sympy_bela.matrices.matrixbase import MatrixBase  # noqa: F401

__all__ = [
    "MatrixCalculus",
    "MatrixDeprecated",
    "MatrixDeterminant",
    "MatrixEigen",
    "MatrixReductions",
    "MatrixSubspaces",
]


class MatrixDeterminant(MatrixCommon):
    """Provides basic matrix determinant operations."""


class MatrixReductions(MatrixDeterminant):
    """Provides basic matrix row/column operations."""


class MatrixSubspaces(MatrixReductions):
    """Provides methods relating to the fundamental subspaces of a matrix."""


class MatrixEigen(MatrixSubspaces):
    """Provides basic matrix eigenvalue/vector operations."""


class MatrixCalculus(MatrixCommon):
    """Provides calculus-related matrix operations."""


class MatrixDeprecated(MatrixCommon):
    """A class to house deprecated matrix methods."""


for _cls in (
    MatrixDeterminant,
    MatrixReductions,
    MatrixSubspaces,
    MatrixEigen,
    MatrixCalculus,
    MatrixDeprecated,
):
    _r._native_install(_cls, _cls.__name__)
