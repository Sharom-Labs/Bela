"""Ordinary editor state and source errors, shared by both adapters."""

from _native_case_types import ST, E, T

KEY = T("sympy.tensor.array.expressions.array_expressions._EditArrayContraction")
ARG = T("sympy.tensor.array.expressions.array_expressions._ArgE")
A = E("MatrixSymbol('A',2,2)")
B = E("MatrixSymbol('B',2,2)")
PRODUCT = ST("_array_tensor_product", A, B)
CONTRACTION = ST("_array_contraction", PRODUCT, (1, 2))
DIAGONAL = ST("_array_diagonal", PRODUCT, (0, 3))


def editor(base=CONTRACTION):
    return ST("_obj_construct", KEY, base)


CASES = [
    ("_EditArrayContraction.__init__", [ST("_obj_new", KEY), PRODUCT], {}),
    ("_EditArrayContraction.__init__", [ST("_obj_new", KEY), None], {}),
    ("_EditArrayContraction.get_new_contraction_index", [editor()], {}),
    ("_EditArrayContraction.refresh_indices", [editor()], {}),
    ("_EditArrayContraction.merge_scalars", [editor()], {}),
    ("_EditArrayContraction.to_array_contraction", [editor()], {}),
    ("_EditArrayContraction.to_array_contraction", [editor(DIAGONAL)], {}),
    ("_EditArrayContraction.get_contraction_indices", [editor()], {}),
    ("_EditArrayContraction.get_mapping_for_index", [editor(), 0], {}),
    ("_EditArrayContraction.get_mapping_for_index", [editor(), 1], {}),
    ("_EditArrayContraction.get_contraction_indices_to_ind_rel_pos", [editor()], {}),
    ("_EditArrayContraction.count_args_with_index", [editor(), 0], {}),
    ("_EditArrayContraction.get_args_with_index", [editor(), 0], {}),
    ("_EditArrayContraction.track_permutation_start", [editor()], {}),
    (
        "_EditArrayContraction.get_absolute_free_range",
        [editor(), ST("_obj_construct", ARG, A)],
        {},
    ),
    ("_EditArrayContraction.get_absolute_range", [editor(), None], {}),
]
