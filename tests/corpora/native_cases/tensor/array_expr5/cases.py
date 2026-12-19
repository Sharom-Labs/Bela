"""Array-expression conversions with genuine constructor fixtures."""

from _native_case_types import ST, E


def node(name, *args):
    return ST("tensor.array.expressions.array_expressions." + name, *args)


x = node("ArraySymbol", E("X"), (2, 2))
y = node("ArraySymbol", E("Y"), (2, 2))
p = node("ArrayTensorProduct", x, y)
c = node("ArrayContraction", p, (1, 2))
d = node("ArrayDiagonal", p, (0, 2), (1, 3))
perm = node("PermuteDims", p, [0, 2, 1, 3])
ident = node(
    "ArrayContraction", node("ArrayTensorProduct", E("Identity(2)"), x), (1, 2)
)
CASES = [
    ("convert_matrix_to_array", [E("MatrixSymbol('M',2,2)*MatrixSymbol('N',2,2)")], {}),
    ("convert_matrix_to_array", [E("Transpose(MatrixSymbol('M',2,2))")], {}),
    ("convert_array_to_matrix", [c], {}),
    ("convert_array_to_matrix", [x], {}),
    ("identify_removable_identity_matrices", [ident], {}),
    ("identify_hadamard_products", [d], {}),
    ("remove_identity_matrices", [ident], {}),
    ("nest_permutation", [perm], {}),
    ("nest_permutation", [3], {}),
    ("nest_permutation", [None], {}),
    ("PermuteDims.nest_permutation", [perm], {}),
    ("ArrayContraction.split_multiple_contractions", [c], {}),
    (
        "ArrayContraction.split_multiple_contractions",
        [node("ArrayContraction", p, (0, 2, 3))],
        {},
    ),
    ("ArrayContraction.flatten_contraction_of_diagonal", [c], {}),
    (
        "ArrayContraction.flatten_contraction_of_diagonal",
        [node("ArrayContraction", node("ArrayDiagonal", p, (0, 2)), (0, 1))],
        {},
    ),
    (
        "ArrayContraction.sort_args_by_name",
        [node("ArrayContraction", node("ArrayTensorProduct", y, x), (1, 2))],
        {},
    ),
    ("convert_array_to_indexed", [x, [E("i"), E("j")]], {}),
    ("convert_array_to_indexed", [c, [E("i"), E("j")]], {}),
    ("convert_indexed_to_array", [E("MatrixSymbol('M',2,2)[i,j]")], {}),
    (
        "convert_indexed_to_array",
        [E("MatrixSymbol('M',2,2)[i,j]"), [E("j"), E("i")]],
        {},
    ),
]
