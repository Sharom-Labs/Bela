"""Raw tuple and scalar protocols restored under the round-seven speed rule."""

from _native_case_types import E

CASES = [
    ("bitcount", [0], {}),
    ("bitcount", [-1024], {}),
    ("bitcount", ["123456789012345678901234567890"], {}),
    ("bitcount", [17.75], {}),
    ("fastlog", [None], {}),
    ("fastlog", [(0, 0, 0, 0)], {}),
    ("fastlog", [(0, 5, 1, 3)], {}),
    ("fastlog", [[0, 0, 0, 0]], {}),
    ("complex_accuracy", [E("zoo")], {}),
    ("complex_accuracy", [(None, None, None, None)], {}),
    ("complex_accuracy", [((0, 3, -2, 2), None, 50, None)], {}),
    ("complex_accuracy", [(None, (0, 3, -2, 2), None, 40)], {}),
    ("complex_accuracy", [((0, 3, -2, 2), (0, 5, -3, 3), 50, 40)], {}),
    ("complex_accuracy", [((0, 0, 0, 0), (0, 0, 0, 0), 50, 40)], {}),
    ("check_target", [E("x"), (None, None, None, None), 53], {}),
    ("check_target", [E("pi"), ((0, 3, 0, 2), None, 60, None), 53], {}),
    ("Tuple.tuple_count", [E("Tuple(1, 2, 1)"), 1], {}),
    ("Tuple.tuple_count", [E("Tuple(x, y, x)"), E("x")], {}),
    ("Tuple.index", [E("Tuple(1, 2, 1)"), 1], {}),
    ("Tuple.index", [E("Tuple(1, 2, 1)"), 1, 1], {}),
    ("Tuple.index", [E("Tuple(1, 2, 1)"), 1, -1], {}),
    ("Tuple.index", [E("Tuple(1, 2, 1)"), 1, None, None], {}),
    ("Tuple.index", [E("Tuple(1, 2, 1)"), 1, 1, None], {}),
    ("Tuple.index", [E("Tuple(1, 2, 1)"), 1, None, 3], {}),
    ("Tuple.index", [E("Tuple(1, 2, 1)"), 1, -(10**100), None], {}),
    ("Tuple.index", [E("Tuple(1, 2, 1)"), 1], {"start": 1, "stop": 20}),
]
