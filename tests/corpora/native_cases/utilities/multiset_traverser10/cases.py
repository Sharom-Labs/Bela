"""Actual public construction and writes, no class-specific state codec."""

from _native_case_types import OB

KEY = "sympy.utilities.enumerative.MultisetPartitionTraverser"
PC = "sympy.utilities.enumerative.PartComponent"


def part():
    return [OB(PC, c=0, u=2, v=2), OB(PC, c=1, u=1, v=1)]


def initialized():
    return OB(KEY, pstack=part() + [OB(PC) for _ in range(5)], f=[0, 2, 0, 0], lpart=0)


CASES = [
    ("MultisetPartitionTraverser.db_trace", [OB(KEY, debug=debug), "message"], {})
    for debug in [False, True]
]
CASES += [
    ("MultisetPartitionTraverser.decrement_part", [OB(KEY), value], {})
    for value in [[], part()]
]
CASES += [
    ("MultisetPartitionTraverser.decrement_part_small", [OB(KEY), part(), ub], {})
    for ub in [1, 2, 4]
]
CASES += [
    ("MultisetPartitionTraverser.decrement_part_large", [OB(KEY), part(), amt, lb], {})
    for amt in [0, 1]
    for lb in [0, 1, 3]
]
CASES += [
    ("MultisetPartitionTraverser.decrement_part_range", [OB(KEY), part(), lb, ub], {})
    for lb, ub in [(0, 2), (1, 3), (3, 2)]
]
CASES += [
    ("MultisetPartitionTraverser." + method, [initialized()], {})
    for method in ["top_part", "spread_part_multiplicity"]
]
CASES += [
    ("MultisetPartitionTraverser." + method, [OB(KEY), values], {})
    for method in ["count_partitions", "count_partitions_slow"]
    for values in [[1], [2, 1], [2, 2], []]
]
CASES += [
    ("MultisetPartitionTraverser." + method, [OB(KEY), values, *bounds], {})
    for method, bounds in [
        ("enum_all", ()),
        ("enum_small", (2,)),
        ("enum_large", (1,)),
        ("enum_range", (1, 2)),
    ]
    for values in [[1], [2, 1], []]
]
