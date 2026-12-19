"""Portable forward/inverse CSE index updates, including source errors."""

from _native_case_types import OB, E

OP = "FuncArgTracker.update_func_argset"


def tracker():
    return OB(
        "sympy.simplify.cse_main.FuncArgTracker", [E("x+y"), E("x+y+z"), E("x+z")]
    )


CASES = []
for index in [0, 1, 2, -1, 99, None]:
    for new in [[], [0], [2, 0], [99], None, [[1]]]:
        CASES.append((OP, [tracker(), index, new], {}))
CASES += [
    (OP, [], {}),
    (OP, [None], {}),
    (OP, [None, 0], {}),
    (OP, [None, 0, [], None], {}),
    (OP, [], {"unknown": 1}),
    (OP, [None, 0, []], {"new_argset": []}),
]
