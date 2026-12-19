"""Trivial dense GCD and PRS results retain original sequence kinds."""

from _native_case_types import D

CASES = []
for domain in ("ZZ", "QQ"):
    for f, g in (
        ((), ()),
        ((), (1, 2)),
        ((1, 2), ()),
        ([], (2, 4)),
        ((-1, 2), []),
        ((1, 0, -1), (1, -1)),
    ):
        for name in ("dup_inner_gcd", "dup_euclidean_prs"):
            CASES.append((name, [f, g, D(domain)], {}))
