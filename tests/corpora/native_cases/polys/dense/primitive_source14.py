"""Reviewed source traversal and lazy-return cases for dense content."""
from _native_case_types import D

CASES = [
    (op, [f, level, D(domain)], {})
    for op in ("dmp_content", "dmp_primitive")
    for domain in ("ZZ", "QQ", "GF(5)")
    for f, level in (([[1], [2]], 2), ([[1], None], 1), ([], 1), ([[True, 2], [3]], 1))
]

# R1.16: simplification must compute observable cofactor divisions.
for leading in (False, 0, True):
    for depth in (1, 2):
        f, g = [leading, 2], [3]
        for _ in range(depth):
            f, g = [f], [g]
        for op in ("dmp_content", "dmp_primitive"):
            CASES.append((op, [[f, g], depth + 1, D("QQ")], {}))

# R1.17: the multivariate entry points do not switch to dup at level zero.
CASES += [
    (op, [f, level, D("ZZ")], {})
    for op in ("dmp_content", "dmp_primitive")
    for f, level in (([1], -1), ([[1]], 0), ([1, 2], 0), ([], 0))
]
