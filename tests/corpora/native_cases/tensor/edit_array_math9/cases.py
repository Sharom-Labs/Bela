"""Mathematical constructors and real captured index transforms."""

from _native_case_types import ST, C, E, T

A = E("MatrixSymbol('A',2,2)")
B = E("MatrixSymbol('B',2,2)")
P = ST("_array_tensor_product", A, B)
CASES = [
    ("_get_mapping_from_subranks", [[2, 0, 3]], {}),
    ("_get_mapping_from_subranks", [[-1, 2]], {}),
    ("_array_tensor_product", [A, B], {}),
    ("_array_tensor_product", [A], {}),
    ("_array_tensor_product", [A], {"canonicalize": False}),
    ("_array_contraction", [P, (1, 2)], {}),
    ("_array_contraction", [P], {}),
    ("_array_diagonal", [P, (0, 3)], {}),
    ("_array_diagonal", [P], {}),
    ("_permute_dims", [P, (3, 2, 1, 0)], {}),
    ("_a2m_tensor_product", [A, B], {}),
    ("_a2m_tensor_product", [2, 3], {}),
    (
        "ArrayContraction._push_indices_down",
        [
            C("tensor.array.expressions.array_expressions.ArrayContraction"),
            [(1, 2)],
            [(0, 1), (2, 3)],
        ],
        {},
    ),
    (
        "_obj_slot",
        [ST("_build_push_indices_down_func_transformation", [1, 2]), T("call"), 3],
        {},
    ),
    ("_build_push_indices_down_func_transformation", [[]], {}),
    (
        "_apply_recursively_over_nested_lists",
        [ST("_build_push_indices_down_func_transformation", [1, 2]), [0, [1, 2]]],
        {},
    ),
]
