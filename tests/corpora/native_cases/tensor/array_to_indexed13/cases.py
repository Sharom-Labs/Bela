"""Stateful visitor and its metadata helpers, with real array nodes."""

from _native_case_types import ST, E, M, T

KEY = T("sympy.tensor.array.expressions.from_array_to_indexed._ConvertArrayToIndexed")


def node(name, *args):
    return ST("tensor.array.expressions.array_expressions." + name, *args)


def visitor():
    return ST("_obj_construct", KEY)


A = node("ArraySymbol", E("A"), (2, 2))
B = node("ArraySymbol", E("B"), (2, 2))
PRODUCT = node("ArrayTensorProduct", A, B)
CONTRACTION = node("ArrayContraction", PRODUCT, (1, 2))
DIAGONAL = node("ArrayDiagonal", A, (0, 1))
PERMUTED = node("PermuteDims", A, [1, 0])
I, J = E("i"), E("j")

CASES = [
    ("_ConvertArrayToIndexed.__init__", [ST("_obj_new", KEY)], {}),
    ("_ConvertArrayToIndexed.do_convert", [visitor(), A, [I, J]], {}),
    ("_ConvertArrayToIndexed.do_convert", [visitor(), PRODUCT, [I, J, I, J]], {}),
    ("_ConvertArrayToIndexed.do_convert", [visitor(), CONTRACTION, [I, J]], {}),
    ("_ConvertArrayToIndexed.do_convert", [visitor(), DIAGONAL, [I]], {}),
    ("_ConvertArrayToIndexed.do_convert", [visitor(), PERMUTED, [I, J]], {}),
    ("_ConvertArrayToIndexed.do_convert", [visitor(), A, [I]], {}),
    (
        "_ConvertArrayToIndexed.do_convert",
        [ST("_obj_new", KEY), CONTRACTION, [I, J]],
        {},
    ),
    ("get_shape", [A], {}),
    ("get_shape", [PRODUCT], {}),
    ("get_shape", [M("((1, 2), (3, 4))")], {}),
    ("get_shape", [3], {}),
    ("get_shape", [None], {}),
    ("_get_array_element_or_slice", [A, [I, J]], {}),
    ("_get_array_element_or_slice", [A, [I]], {}),
    ("_get_array_element_or_slice", [A, [-1, 0]], {}),
    ("_apply_permutation_to_list", [3, [I, J]], {}),
]
