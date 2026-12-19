"""Array expressions: expressions representing N-dimensional arrays without
evaluating them (``sympy.tensor.array.expressions``), native in
``bela_core::tensor::array_expr``."""

__all__ = [
    "ArrayAdd",
    "ArrayContraction",
    "ArrayDiagonal",
    "ArrayElement",
    "ArrayElementwiseApplyFunc",
    "ArraySymbol",
    "ArrayTensorProduct",
    "OneArray",
    "PermuteDims",
    "Reshape",
    "ZeroArray",
    "array_derive",
    "convert_array_to_indexed",
    "convert_array_to_matrix",
    "convert_indexed_to_array",
    "convert_matrix_to_array",
]  # fmt: skip

# The deprecated modules too are importable from the package, as in SymPy.
from sympy_bela.tensor.array.expressions import (
    conv_array_to_indexed as conv_array_to_indexed,
)
from sympy_bela.tensor.array.expressions import (
    conv_array_to_matrix as conv_array_to_matrix,
)
from sympy_bela.tensor.array.expressions import (
    conv_indexed_to_array as conv_indexed_to_array,
)
from sympy_bela.tensor.array.expressions import (
    conv_matrix_to_array as conv_matrix_to_array,
)
from sympy_bela.tensor.array.expressions.array_expressions import (
    ArrayAdd,
    ArrayContraction,
    ArrayDiagonal,
    ArrayElement,
    ArrayElementwiseApplyFunc,
    ArraySymbol,
    ArrayTensorProduct,
    OneArray,
    PermuteDims,
    Reshape,
    ZeroArray,
)
from sympy_bela.tensor.array.expressions.arrayexpr_derivatives import array_derive
from sympy_bela.tensor.array.expressions.from_array_to_indexed import (
    convert_array_to_indexed,
)
from sympy_bela.tensor.array.expressions.from_array_to_matrix import convert_array_to_matrix
from sympy_bela.tensor.array.expressions.from_indexed_to_array import (
    convert_indexed_to_array,
)
from sympy_bela.tensor.array.expressions.from_matrix_to_array import convert_matrix_to_array
