"""DomainMatrix arithmetic wrappers delegate to existing shared methods."""

from _native_case_types import DMX, E, K

CASES = []
for name in ("__add__", "__sub__"):
    for domain in ("ZZ", "QQ"):
        CASES.append(
            (
                f"DomainMatrix.{name}",
                [DMX([[1, 2], [3, 4]], domain), DMX([[2, 0], [0, 2]], "ZZ")],
                {},
            )
        )
    CASES.append((f"DomainMatrix.{name}", [None, 2], {}))
for rows in ([[1, 2]], [[1, 0], [0, 1]], []):
    CASES.append(("DomainMatrix.__neg__", [DMX(rows, "ZZ")], {}))
for exponent in (0, 1, 2, 3, -1, True, E("Rational(1,2)")):
    CASES.append(("DomainMatrix.__pow__", [DMX([[1, 1], [0, 1]], "QQ"), exponent], {}))


for matrices in ([DMX([[1]], "ZZ")], [DMX([[1]], "ZZ"), DMX([[2]], "ZZ")]):
    CASES.append(("DomainMatrix._unify_domain", [K("DomainMatrix"), *matrices], {}))
    CASES.append(
        ("DomainMatrix._unify_fmt", [K("DomainMatrix"), *matrices], {"fmt": "dense"})
    )
