"""General four-field tracker construction, value ordering and insertion."""

from _native_case_types import OB, E

KEY = "sympy.simplify.cse_main.FuncArgTracker"
FUNCTIONS = [E("f(x,y)"), E("g(y,z)")]
CASES = [
    ("FuncArgTracker.__init__", [OB(KEY, []), FUNCTIONS], {}),
    ("FuncArgTracker.get_args_in_value_order", [OB(KEY, FUNCTIONS), [2, 0, 1]], {}),
    ("FuncArgTracker.get_args_in_value_order", [OB(KEY, FUNCTIONS), [2, 0, 2]], {}),
    ("FuncArgTracker.get_args_in_value_order", [OB(KEY, FUNCTIONS), []], {}),
    ("FuncArgTracker.get_args_in_value_order", [OB(KEY, FUNCTIONS), [-1, 0]], {}),
    ("FuncArgTracker.get_args_in_value_order", [OB(KEY, []), [0]], {}),
    ("FuncArgTracker.get_args_in_value_order", [OB(KEY, FUNCTIONS), [5]], {}),
    ("FuncArgTracker.get_or_add_value_number", [OB(KEY, FUNCTIONS), E("y")], {}),
    ("FuncArgTracker.get_or_add_value_number", [OB(KEY, FUNCTIONS), E("w")], {}),
    ("FuncArgTracker.get_or_add_value_number", [OB(KEY, []), None], {}),
    ("FuncArgTracker.get_or_add_value_number", [OB(KEY, []), [1]], {}),
]
