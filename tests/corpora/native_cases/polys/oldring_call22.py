"""Source domain-call delegation through genuine old fraction fields."""

from _native_case_types import ST, D, E

FIELD = ST("Domain.old_frac_field", D("QQ"), E("x"))
CASES = [
    ("Domain.__call__", [FIELD, ([1, 1], [1, -1])], {}),
    ("Domain.__call__", [FIELD, ([], [1])], {}),
    ("Domain.__call__", [FIELD, ([7], [3])], {}),
]
