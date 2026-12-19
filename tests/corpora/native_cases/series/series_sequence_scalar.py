"""Sequence constructors and scalar methods, with shared typed fixtures."""

from _native_case_types import ST, E

F = ST("series.sequences.sequence", E("n**2"), (E("n"), 0, E("oo")))
P = ST("series.sequences.sequence", [1, 2, 3], (E("n"), 0, 8))
EMPTY = ST("series.sequences.sequence", (), None)
CASES = [
    ("sequence", [E("n**2")], {}),
    ("sequence", [[1, 2, 3]], {"limits": (E("n"), 0, 5)}),
    ("sequence", [[]], {}),
    ("SeqBase.coeff", [F, 3], {}),
    ("SeqBase.coeff", [P, 4], {}),
    ("SeqBase.coeff", [P, 12], {}),
    ("SeqBase.find_linear_recurrence", [F, 10], {}),
    ("SeqBase.find_linear_recurrence", [F, 10], {"d": 2}),
    ("SeqBase.find_linear_recurrence", [F, 10], {"gfvar": E("x")}),
]
