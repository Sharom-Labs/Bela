"""Source reads precede projection for polynomial GCD and field LCM."""
from _native_case_types import D

CASES = [
    (op, [f, g, level, D(domain)], {})
    for op, f, g, level in (
        ("dmp_gcd", [[1], [2]], [[3]], 0),
        ("dmp_ff_lcm", [[5], [2]], [[3]], 4),
    )
    for domain in ("ZZ", "QQ", "GF(5)")
] + [
    (op, [f, g, level, D(domain)], {})
    for op in ("dmp_gcd", "dmp_ff_lcm")
    for domain in ("ZZ", "QQ")
    for f, g, level in (([4, 0, -4], [2, -2], 0), ([[1, 0], [1]], [[1, 0]], 1))
]

# R1.16: a GCD-only caller still runs source cofactor divisions.
for leading in (False, 0, True):
    for depth in (1, 2):
        f, g = [leading, 2], [3]
        for _ in range(depth):
            f, g = [f], [g]
        for op in ("dmp_gcd", "dmp_ff_lcm"):
            CASES.append((op, [f, g, depth, D("QQ")], {}))

# R1.17: signed levels must reach raw multiplication/deflation.
CASES += [(op, [[4, 0, 0], [2, -2], -1, D("ZZ")], {}) for op in ("dmp_gcd", "dmp_ff_lcm")]
