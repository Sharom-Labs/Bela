"""Real native coset states and exact source wrapper/binding behavior."""

from _native_case_types import CT, T

CASES = [
    ("CosetTable.modified_rep", [CT([[None, None]] * 3, parents), k], {})
    for parents in [[0, 1, 2], [0, 0, 1]]
    for k in [0, 1, 2, 3, True]
]
CASES += [
    ("CosetTable.modified_rep", [value, 0], {}) for value in [None, 1, [], {}, T("raw")]
]
CASES += [("CosetTable.modified_rep", args, {}) for args in [[], [None], [None, 1, 2]]]
