"""Portable common-argument counting, cutoffs, duplicate inputs and errors."""

from _native_case_types import OB, E

OP = "FuncArgTracker.get_common_arg_candidates"


def tracker():
    return OB(
        "sympy.simplify.cse_main.FuncArgTracker", [E("x+y"), E("x+y+z"), E("x+z")]
    )


CASES = [
    (OP, [tracker(), args, minimum], {})
    for args in [[0], [1], [0, 1], [0, 2], [2, 1, 0], [0, 0], [0, 0, 1], [99], [[1]]]
    for minimum in [-1, 0, 1, 2, None]
]
CASES += [
    (OP, [], {}),
    (OP, [None], {}),
    (OP, [None, [], 0, 1], {}),
    (OP, [], {"unknown": 1}),
    (OP, [None, []], {"argset": []}),
]
