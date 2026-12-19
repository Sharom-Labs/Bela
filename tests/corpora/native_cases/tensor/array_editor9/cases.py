"""Array editor argument fields and the shared rank helper."""

from _native_case_types import ST, E, M, T

KEY = T("sympy.tensor.array.expressions.array_expressions._ArgE")


def argument(element, *indices):
    return ST("_obj_construct", KEY, element, *indices)


CASES = [
    ("_ArgE.__init__", [ST("_obj_new", KEY), 3], {}),
    ("_ArgE.__init__", [ST("_obj_new", KEY), 3, [None, 2]], {}),
    ("_ArgE.__init__", [ST("_obj_new", KEY), 3, False], {}),
    ("_ArgE.__str__", [argument(3)], {}),
    ("_ArgE.__repr__", [argument(3, [None, 2])], {}),
    ("_ArgE.__str__", [argument(M("((1, 2), (3, 4))"))], {}),
    ("get_rank", [3], {}),
    ("get_rank", [None], {}),
    ("get_rank", [E("x")], {}),
    ("get_rank", [M("((1, 2), (3, 4))")], {}),
    ("get_rank", [E("MatrixSymbol('M',2,3)[0,1]")], {}),
]
