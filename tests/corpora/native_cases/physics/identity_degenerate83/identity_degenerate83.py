"""Real equivalent-id data in ordinary Source-legal field records."""

from _native_case_types import OB, T

HOME = "sympy.physics.quantum.matrixcache.MatrixCache"


def record(values):
    return OB(HOME, equivalent_ids=values)


CASES = [
    ("is_degenerate", [[], None], {}),
    ("is_degenerate", [[record({(1, 2), (2, 1)})], (2, 1)], {}),
    ("is_degenerate", [[record({(1, 2), (2, 1)})], (1, 1)], {}),
    ("is_degenerate", [(record([]), record([(3, 4)])), (3, 4)], {}),
    ("is_degenerate", [[record(T("αβ"))], T("α")], {}),
    ("is_degenerate", [[record({T("x"): 1})], T("x")], {}),
    ("is_degenerate", [[record(frozenset({(1, 2)}))], (1, 2)], {}),
    ("is_degenerate", [[record({(1, 2)})], [1, 2]], {}),
    ("is_degenerate", [[record(None)], 1], {}),
    ("is_degenerate", [[OB(HOME)], 1], {}),
    ("is_degenerate", [None, 1], {}),
    ("is_degenerate", [[record(T("abc"))], 1], {}),
    ("is_degenerate", [], {}),
    ("is_degenerate", [[], None], {"bad": True}),
]
