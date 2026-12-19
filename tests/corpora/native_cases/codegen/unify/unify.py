"""Cases of the plain-data helpers of `sympy.unify.core`."""

from _native_case_types import T

CASES = [
    ("index", [(T("a"), T("b"), T("c")), [0, 2]], {}),
    ("index", [[1, 2, 3], [2, 0]], {}),
    ("index", [(1, 2, 3), [-1]], {}),
    ("index", [(1, 2), [5]], {}),
    ("index", [5, [0]], {}),
    ("unify.partition", [(10, 20, 30, 40), [[0, 3], [1, 2]]], {}),
    ("unify.partition", [[1, 2, 3], [[0], [1, 2]]], {}),
    ("unify.partition", [(1, 2), [[3]]], {}),
    ("unify.assoc", [{T("a"): 1}, T("b"), 2], {}),
    ("unify.assoc", [{1: 2}, 1, 3], {}),
    ("unify.assoc", [{}, 1, 3], {}),
    ("unify.assoc", [5, 1, 2], {}),
    ("is_args", [(1, 2)], {}),
    ("is_args", [[1]], {}),
    ("is_args", [{1, 2}], {}),
    ("is_args", [1], {}),
    ("is_args", [T("a")], {}),
    ("is_args", [], {}),
    ("allcombinations", [(1, 2), (1, 2, 3), T("associative")], {}),
    ("allcombinations", [(1, 2), (1, 2, 3), T("commutative")], {}),
    ("allcombinations", [(1, 2, 3), (1, 2), T("associative")], {}),
    ("allcombinations", [(1, 2), (5, 6), None], {}),
    ("allcombinations", [(1, 2), (1, 2), 11], {}),
    ("allcombinations", [(), (1,), None], {}),
    ("allcombinations", [(1, 2), (1, 2, 3), T("bogus")], {}),
]
