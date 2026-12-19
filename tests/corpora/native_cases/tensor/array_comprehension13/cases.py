"""Array comprehension state, expansion and source validation errors."""

from _native_case_types import ST, E, T

KEY = T("sympy.tensor.array.array_comprehension.ArrayComprehension")
I, J, N = E("i"), E("j"), E("n")


def array(*limits):
    return ST("_obj_construct", KEY, I, *(limits or [(I, 1, 2)]))


CLS = ST("_obj_class", array())
CASES = [
    ("ArrayComprehension.__new__", [CLS, I, (I, 1, 2)], {}),
    ("ArrayComprehension.__new__", [CLS, I, (I, 2, 1)], {}),
    ("ArrayComprehension.__new__", [CLS, I, (I, 1)], {}),
    ("ArrayComprehension.__new__", [CLS, I, (I, I, 3)], {}),
    ("ArrayComprehension.__new__", [CLS, I, (I, 1, 2)], {"real": True}),
    ("ArrayComprehension._check_limits_validity", [CLS, I, [(I, 1, 2)]], {}),
    ("ArrayComprehension._check_limits_validity", [CLS, I, [(I, 1, [2])]], {}),
    ("ArrayComprehension._calculate_shape_from_limits", [CLS, [(I, 1, N)]], {}),
    ("ArrayComprehension._calculate_loop_size", [CLS, (2, N)], {}),
    ("ArrayComprehension._calculate_loop_size", [CLS, ()], {}),
    ("ArrayComprehension.rank", [array()], {}),
    ("ArrayComprehension.__len__", [array()], {}),
    ("ArrayComprehension.__len__", [array((I, 1, N))], {}),
    ("ArrayComprehension.doit", [array()], {}),
    ("ArrayComprehension.doit", [array((I, 1, N))], {"deep": False}),
    ("ArrayComprehension._expand_array", [array()], {}),
    ("ArrayComprehension._get_element", [array(), (3,)], {}),
    ("ArrayComprehension.tolist", [array()], {}),
    ("ArrayComprehension.tolist", [array((I, 1, N))], {}),
    ("ArrayComprehension.tomatrix", [array()], {}),
    ("ArrayComprehension.tomatrix", [array((I, 1, 2), (J, 1, 2))], {}),
]

for function in (None, [1, None, [2]], E("Matrix([[1, 2]])")):
    raw = ST("_obj_construct", KEY, function, (I, 1, 2))
    CASES.append(("ArrayComprehension.rank", [raw], {}))

CASES.extend(
    [
        ("ArrayComprehension._check_limits_validity", [CLS, I, [42]], {}),
        ("ArrayComprehension._calculate_shape_from_limits", [CLS, [42]], {}),
    ]
)
