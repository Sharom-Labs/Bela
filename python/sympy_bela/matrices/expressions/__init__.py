"""Matrix expressions (``sympy.matrices.expressions``)."""

from sympy_bela.matrices.expressions import factorizations, fourier  # noqa: F401 (registered)
from sympy_bela.matrices.expressions.adjoint import Adjoint
from sympy_bela.matrices.expressions.applyfunc import ElementwiseApplyFunction
from sympy_bela.matrices.expressions.blockmatrix import (
    BlockDiagMatrix,
    BlockMatrix,
    block_collapse,
    blockcut,
)
from sympy_bela.matrices.expressions.companion import CompanionMatrix
from sympy_bela.matrices.expressions.determinant import Determinant, Permanent, det, per
from sympy_bela.matrices.expressions.diagonal import (
    DiagMatrix,
    DiagonalMatrix,
    DiagonalOf,
    diagonalize_vector,
)
from sympy_bela.matrices.expressions.dotproduct import DotProduct
from sympy_bela.matrices.expressions.funcmatrix import FunctionMatrix
from sympy_bela.matrices.expressions.hadamard import (
    HadamardPower,
    HadamardProduct,
    hadamard_power,
    hadamard_product,
)
from sympy_bela.matrices.expressions.inverse import Inverse
from sympy_bela.matrices.expressions.kronecker import (
    KroneckerProduct,
    combine_kronecker,
    kronecker_product,
)
from sympy_bela.matrices.expressions.matadd import MatAdd
from sympy_bela.matrices.expressions.matexpr import (
    MatrixElement,
    MatrixExpr,
    MatrixSymbol,
    matrix_symbols,
)
from sympy_bela.matrices.expressions.matmul import MatMul
from sympy_bela.matrices.expressions.matpow import MatPow
from sympy_bela.matrices.expressions.permutation import MatrixPermute, PermutationMatrix
from sympy_bela.matrices.expressions.slice import MatrixSlice
from sympy_bela.matrices.expressions.special import (
    GenericIdentity,
    GenericZeroMatrix,
    Identity,
    OneMatrix,
    ZeroMatrix,
)
from sympy_bela.matrices.expressions.trace import Trace, trace
from sympy_bela.matrices.expressions.transpose import Transpose, transpose

__all__ = [
    "Adjoint",
    "BlockDiagMatrix",
    "BlockMatrix",
    "CompanionMatrix",
    "Determinant",
    "DiagMatrix",
    "DiagonalMatrix",
    "DiagonalOf",
    "DotProduct",
    "FunctionMatrix",
    "HadamardPower",
    "HadamardProduct",
    "Identity",
    "Inverse",
    "KroneckerProduct",
    "MatAdd",
    "MatMul",
    "MatPow",
    "MatrixExpr",
    "MatrixPermute",
    "MatrixSlice",
    "MatrixSymbol",
    "OneMatrix",
    "Permanent",
    "PermutationMatrix",
    "Trace",
    "Transpose",
    "ZeroMatrix",
    "block_collapse",
    "combine_kronecker",
    "det",
    "diagonalize_vector",
    "hadamard_power",
    "hadamard_product",
    "kronecker_product",
    "matrix_symbols",
    "per",
    "trace",
]
from sympy_bela.matrices.expressions.sets import MatrixSet

__all__ += ["MatrixSet", "blockcut"]

# Not in SymPy's __all__, but importable from here.
_ = (
    ElementwiseApplyFunction,
    GenericIdentity,
    GenericZeroMatrix,
    MatrixElement,
    transpose,
)
