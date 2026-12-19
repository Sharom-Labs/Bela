"""Rectangle-edge gcd-free basis: canonical boxes and root counts."""

from _native_case_types import D

CASES = []
for degree in (8, 20, 40):
    f = [1] + [0] * (degree - 2) + [1, 1]
    CASES.append(("dup_isolate_complex_roots_sqf", [f, D("ZZ")], {}))
    CASES.append(("dup_count_complex_roots", [f, D("ZZ")], {}))
