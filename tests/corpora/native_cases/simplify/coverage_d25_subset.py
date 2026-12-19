"""Ordered CSE subset candidates from real portable tracker instances."""

from _native_case_types import OB, E

OP = "FuncArgTracker.get_subset_candidates"


def tracker():
    return OB(
        "sympy.simplify.cse_main.FuncArgTracker", [E("x+y"), E("x+y+z"), E("x+z")]
    )


CASES = []
for args in [[], [0], [1], [0, 1], [0, 2], [2, 0], [0, 0], [99]]:
    for restrict in [None, [], [0], [1, 2]]:
        CASES.append((OP, [tracker(), args, restrict], {}))
for restrict in [False, True, 1, [[1]]]:
    CASES.append((OP, [tracker(), [0], restrict], {}))

CASES += [
    (OP, [], {}),
    (OP, [None], {}),
    (OP, [None, []], {}),
    (OP, [None, [], None, None], {}),
    (OP, [], {"unknown": 1}),
    (OP, [None, []], {"argset": []}),
]
