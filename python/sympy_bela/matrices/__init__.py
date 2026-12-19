"""Matrices (``sympy.matrices``): the explicit ``Matrix`` and
``ImmutableMatrix`` and the matrix expressions.

- ``matrixbase``: ``MatrixBase``, the methods of the explicit matrices.
- ``dense``: ``Matrix`` (``MutableDenseMatrix``) and the constructors.
- ``immutable``: ``ImmutableMatrix``, an explicit matrix that is an
  expression.
- ``expressions``: ``MatrixSymbol``, ``MatAdd``, ``MatMul``, ...
"""

from sympy_bela.matrices import _native as _native_helpers
from sympy_bela.matrices import matrixbase as _matrixbase
from sympy_bela.matrices.dense import (
    GramSchmidt,
    Matrix,
    MutableDenseMatrix,
    MutableMatrix,
    casoratian,
    diag,
    eye,
    hessian,
    jordan_cell,
    list2numpy,
    matrix2numpy,
    matrix_multiply_elementwise,
    ones,
    randMatrix,
    rot_axis1,
    rot_axis2,
    rot_axis3,
    rot_ccw_axis1,
    rot_ccw_axis2,
    rot_ccw_axis3,
    rot_givens,
    symarray,
    wronskian,
    zeros,
)
from sympy_bela.matrices.exceptions import (
    NonSquareMatrixError,
    ShapeError,
)
from sympy_bela.matrices.expressions import (
    Adjoint,
    BlockDiagMatrix,
    BlockMatrix,
    Determinant,
    DiagMatrix,
    DiagonalMatrix,
    DiagonalOf,
    DotProduct,
    FunctionMatrix,
    HadamardPower,
    HadamardProduct,
    Identity,
    Inverse,
    KroneckerProduct,
    MatAdd,
    MatMul,
    MatPow,
    MatrixExpr,
    MatrixPermute,
    MatrixSet,
    MatrixSlice,
    MatrixSymbol,
    OneMatrix,
    Permanent,
    PermutationMatrix,
    Trace,
    Transpose,
    ZeroMatrix,
    block_collapse,
    det,
    diagonalize_vector,
    hadamard_product,
    kronecker_product,
    matrix_symbols,
    per,
    trace,
)
from sympy_bela.matrices.immutable import ImmutableDenseMatrix, ImmutableMatrix
from sympy_bela.matrices.kind import MatrixKind
from sympy_bela.matrices.matrixbase import DeferredVector, MatrixBase
from sympy_bela.matrices.utilities import dotprodsimp

__all__ = [
    "Adjoint",
    "BlockDiagMatrix",
    "BlockMatrix",
    "DeferredVector",
    "Determinant",
    "DiagMatrix",
    "DiagonalMatrix",
    "DiagonalOf",
    "DotProduct",
    "FunctionMatrix",
    "GramSchmidt",
    "HadamardPower",
    "HadamardProduct",
    "Identity",
    "ImmutableDenseMatrix",
    "ImmutableMatrix",
    "Inverse",
    "KroneckerProduct",
    "MatAdd",
    "MatMul",
    "MatPow",
    "Matrix",
    "MatrixBase",
    "MatrixExpr",
    "MatrixKind",
    "MatrixPermute",
    "MatrixSet",
    "MatrixSlice",
    "MatrixSymbol",
    "MutableDenseMatrix",
    "MutableMatrix",
    "NonSquareMatrixError",
    "OneMatrix",
    "Permanent",
    "PermutationMatrix",
    "ShapeError",
    "Trace",
    "Transpose",
    "ZeroMatrix",
    "block_collapse",
    "casoratian",
    "det",
    "diag",
    "diagonalize_vector",
    "dotprodsimp",
    "eye",
    "hadamard_product",
    "hessian",
    "jordan_cell",
    "kronecker_product",
    "list2numpy",
    "matrix2numpy",
    "matrix_multiply_elementwise",
    "matrix_symbols",
    "ones",
    "per",
    "randMatrix",
    "rot_axis1",
    "rot_axis2",
    "rot_axis3",
    "rot_ccw_axis1",
    "rot_ccw_axis2",
    "rot_ccw_axis3",
    "rot_givens",
    "symarray",
    "trace",
    "wronskian",
    "zeros",
]


def srepr(expr, **settings):
    """SymPy's ``srepr``: also for matrices and Python containers of
    expressions; see ``sympy_bela.printing.repr``."""
    from sympy_bela.printing.repr import srepr as _srepr

    return _srepr(expr, **settings)


# MatrixBase's methods build the classes defined after it.
_matrixbase.Matrix = _matrixbase.MutableDenseMatrix = MutableDenseMatrix
_matrixbase.ImmutableDenseMatrix = ImmutableDenseMatrix
_matrixbase.diag = diag
_matrixbase.zeros = zeros
_matrixbase.srepr = srepr

from sympy_bela.matrices.expressions import blockcut
from sympy_bela.matrices.immutable import ImmutableSparseMatrix
from sympy_bela.matrices.sparse import MutableSparseMatrix, SparseMatrix
from sympy_bela.matrices.sparsetools import banded

__all__ += [
    "ImmutableSparseMatrix",
    "MutableSparseMatrix",
    "SparseMatrix",
    "banded",
    "blockcut",
]
