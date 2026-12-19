"""Owned mutable Todd–Coxeter tables in both adapters."""

from _native_case_types import CT

CASES = [
    ("CosetTable.is_complete", [CT()], {}),
    ("CosetTable.is_complete", [CT(((1, 1), (0, 0)), (0, 1))], {}),
    ("CosetTable.compress", [CT(((1, 1), (0, 0)), (0, 1))], {}),
    ("CosetTable.compress", [CT()], {}),
    ("CosetTable.standardize", [CT(((1, 1), (0, 0)), (0, 1))], {}),
    ("CosetTable.standardize", [CT()], {}),
    ("CosetTable.look_ahead", [CT(((1, 1), (0, 0)), (0, 1))], {}),
    ("CosetTable.look_ahead", [CT()], {}),
    ("CosetTable.rep", [CT(((1, 1), (0, 0)), (0, 0)), 1], {}),
    ("CosetTable.rep", [CT(((1, 1), (0, 0)), (0, 1)), 1], {"modified": True}),
    ("CosetTable.switch", [CT(((1, 1), (0, 0)), (0, 1)), 0, 1], {}),
    ("CosetTable.coincidence_c", [CT(((1, 1), (0, 0)), (0, 1)), 0, 1], {}),
]
