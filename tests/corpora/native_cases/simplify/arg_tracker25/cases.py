"""Ordinary constructed owners, live inverse removal and exact failure keys."""

from _native_case_types import OB, E

KEY = "sympy.simplify.cse_main.FuncArgTracker"
SET = "sympy.core.containers.OrderedSet"
FUNCTIONS = [E("f(x,y)"), E("g(y,z)")]
CASES = [
    ("FuncArgTracker.stop_arg_tracking", [OB(KEY, FUNCTIONS), 0], {}),
    ("FuncArgTracker.stop_arg_tracking", [OB(KEY, FUNCTIONS), 1], {}),
    ("FuncArgTracker.stop_arg_tracking", [OB(KEY, FUNCTIONS), -1], {}),
    ("FuncArgTracker.stop_arg_tracking", [OB(KEY, FUNCTIONS), 8], {}),
    ("FuncArgTracker.stop_arg_tracking", [OB(KEY, []), 0], {}),
    ("FuncArgTracker.stop_arg_tracking", [OB(KEY, [E("f()")]), 0], {}),
    (
        "FuncArgTracker.stop_arg_tracking",
        [
            OB(
                KEY,
                FUNCTIONS,
                arg_to_funcset=[OB(SET, [0]), OB(SET, [1]), OB(SET, [1])],
            ),
            0,
        ],
        {},
    ),
]
