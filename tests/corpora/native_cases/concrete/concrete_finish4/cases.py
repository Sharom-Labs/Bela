"""Recurrences and rational generating functions from exact sequences."""

from _native_case_types import C, E

SEQUENCES = [
    [],
    [1],
    [1, 1, 1, 1, 1, 1],
    [1, 2, 4, 8, 16, 32],
    [0, 1, 1, 2, 3, 5, 8, 13, 21, 34],
    [0, 0, 0, 0, 0, 0],
    [1, 2, 3, 4, 5, 6],
    [1, 4, 9, 16, 25, 36, 49, 64],
    [1, 2, 6, 24, 120, 720],
    [E("1/2"), E("1/4"), E("1/8"), E("1/16"), E("1/32"), E("1/64")],
]
CASES = [("find_simple_recurrence_vector", [v], {}) for v in SEQUENCES]
CASES += [("find_simple_recurrence", [v], {}) for v in SEQUENCES]
CASES += [("find_simple_recurrence", [[1, 2, 4, 8, 16, 32], C("sin"), E("i")], {})]
CASES += [("guess_generating_function_rational", [v], {}) for v in SEQUENCES]
CASES += [
    ("guess_generating_function_rational", [[1, 1, 1, 1, 1, 1], E("t")], {}),
    ("guess_generating_function_rational", [[1, 1, 1, 1, 1, 1], 2], {}),
    ("guess_generating_function_rational", [[1, 1, 1, 1, 1, 1], 2.0], {}),
    ("find_simple_recurrence_vector", [3], {}),
    ("guess_generating_function_rational", [3], {}),
]
