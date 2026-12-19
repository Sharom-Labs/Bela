"""Real shared mutable matrix receivers, not immutable expression snapshots."""

from _native_case_types import MM, E, T

CASES = [
    ("MutableRepMatrix.row_swap", [MM("((1,2),(3,4))"), 0, -1], {}),
    ("MutableRepMatrix.row_swap", [MM("((1,2),(3,4))"), 0, 8], {}),
    ("MutableRepMatrix.col_swap", [MM("((1,2),(3,4))"), -1, 0], {}),
    ("MutableRepMatrix.col_swap", [MM("((1,2),(3,4))"), T("bad"), 0], {}),
    ("MutableRepMatrix.fill", [MM("((1,2),(3,4))"), E("x")], {}),
    ("MutableRepMatrix.fill", [MM("((1,2),(3,4))"), T("x")], {}),
]
