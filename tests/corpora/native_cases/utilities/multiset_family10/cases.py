"""The companion algorithm and generic record visitors."""

from _native_case_types import OB, T

PC = "sympy.utilities.enumerative.PartComponent"


def part():
    return [OB(PC, c=0, u=2, v=2), OB(PC, c=1, u=1, v=1)]


CASES = [("part_key", [values], {}) for values in [[], part()]]
CASES += [("list_visitor", [[[0, 2], 0, part()], [T("a"), T("b")]], {})]
CASES += [
    ("list_visitor", [state, []], {}) for state in [None, [], [[], 0], [[], 0, [], 1]]
]
CASES += [("factoring_visitor", [[[0, 2], 0, part()], [2, 3]], {})]
CASES += [
    ("multiset_partitions_taocp", [values], {}) for values in [[1], [2, 1], [2, 2], []]
]
