"""Old polynomial-ring overrides using the existing shared domain shapes."""

from _native_case_types import AD, DP, OF, X

CASES = []
for ground in ("ZZ", "QQ"):
    r = AD(ground, "x")
    for name in ("gcd", "gcdex", "lcm"):
        for a, b in (("x**2-1", "x-1"), ("0", "x+1"), ("x+1", "2")):
            CASES.append(("PolynomialRingBase." + name, [r, X(r, a), X(r, b)], {}))
    for value in ("x**2-1", "-x-1", "0", "3"):
        for name in (
            "to_sympy",
            "is_positive",
            "is_negative",
            "is_nonpositive",
            "is_nonnegative",
        ):
            CASES.append(("GlobalPolynomialRing." + name, [r, X(r, value)], {}))
    for target in (AD(ground, "x"), AD("QQ", "x", order="ilex")):
        for value in ("x**2-1", "3", "0"):
            CASES.append(
                (
                    "PolynomialRingBase.from_GlobalPolynomialRing",
                    [target, X(r, value), r],
                    {},
                )
            )
    for value in ("x**2-1", "3", "0"):
        CASES.append(
            (
                "OldFractionField.from_GlobalPolynomialRing",
                [OF(ground, "x"), X(r, value), r],
                {},
            )
        )
        CASES.append(
            (
                "PolynomialRing.from_GlobalPolynomialRing",
                [DP(ground, "x"), X(r, value), r],
                {},
            )
        )
for r in (AD("QQ", "x", "y"), AD("QQ", "x", order="ilex")):
    for name in ("gcd", "gcdex", "lcm"):
        CASES.append(("PolynomialRingBase." + name, [r, X(r, "1"), X(r, "1")], {}))
for target, name in (
    (AD("QQ", "x", "y"), "PolynomialRingBase"),
    (AD("QQ", "y", "x"), "PolynomialRingBase"),
    (DP("QQ", "y", "x"), "PolynomialRing"),
    (OF("QQ", "y", "x"), "OldFractionField"),
):
    source = AD("ZZ", "x", "y")
    for value in ("x + 2*y", "3", "0"):
        CASES.append(
            (
                name + ".from_GlobalPolynomialRing",
                [target, X(source, value), source],
                {},
            )
        )
