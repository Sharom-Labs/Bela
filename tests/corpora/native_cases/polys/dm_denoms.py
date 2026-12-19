"""Denominator records compose with domain-matrix results in both adapters."""

from _native_case_types import DMX

CASES = []
for domain, rows in [
    ("QQ", [[(1, 2), (1, 3)], [0, (1, 4)]]),
    ("ZZ", [[1, 2], [0, 3]]),
    ("QQ_I", [[1, 2], [0, 1]]),
    ("QQ(x)", [[1, 2]]),
    ("RR", [[1.5, 0], [0, 2.5]]),
    ("QQ", []),
]:
    for convert in (False, True):
        CASES.append(
            ("DomainMatrix.clear_denoms", [DMX(rows, domain)], {"convert": convert})
        )
