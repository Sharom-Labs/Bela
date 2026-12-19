"""Native set order, lazy predicates and exact raw-argument errors."""

from _native_case_types import E, T

CASES = [
    ("update_sets", [seq, atoms, predicate], {})
    for seq, atoms in [
        ([], set()),
        ([], {0, 1, 2, 3}),
        ([0, 1], {0, 1, 2, 3}),
        ([3, 3], {1, 2, 3, 4}),
        ([1, 2, 3], {1, 2, 3}),
    ]
    for predicate in [None, E("Lambda(x, x > 1)"), E("Lambda(x, Mod(x,2))"), 1]
]
CASES += [
    ("update_sets", [None, set(), None], {}),
    ("update_sets", [[[]], set(), None], {}),
    ("update_sets", [[], None, None], {}),
    ("update_sets", [[], [], None], {}),
    ("update_sets", [[], frozenset({1}), None], {}),
    ("update_sets", [[], {1}, T("not callable")], {}),
    ("update_sets", [], {}),
    ("update_sets", [[], set()], {}),
    ("update_sets", [[], set(), None, 1], {}),
]
