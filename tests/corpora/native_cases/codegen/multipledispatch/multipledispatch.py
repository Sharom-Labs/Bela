"""Cases of the plain-data helpers of `sympy.multipledispatch.utils`."""

from _native_case_types import C

CASES = [
    ("expand_tuples", [[1, (2, 3)]], {}),
    ("expand_tuples", [[(1, 2), (3, 4)]], {}),
    ("expand_tuples", [[1, 2]], {}),
    ("expand_tuples", [[]], {}),
    ("expand_tuples", [(1, (2, 3))], {}),
    ("expand_tuples", [5], {}),
    ("reverse_dict", [{1: (2, 3), 4: (2,)}], {}),
    ("reverse_dict", [{1: [2], 3: [2], 5: [6]}], {}),
    ("reverse_dict", [{}], {}),
    ("reverse_dict", [{1: 2}], {}),
    ("reverse_dict", [5], {}),
    ("groupby", [C("Abs"), [1, -1, 2]], {}),
    ("groupby", [C("Abs"), []], {}),
    ("groupby", [5, [1]], {}),
]
