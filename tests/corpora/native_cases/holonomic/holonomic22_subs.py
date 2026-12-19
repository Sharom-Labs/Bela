"""Real dense fractions, exact and numerical substitution and early returns."""

from _native_case_types import DMPV, DP, OB, RG, D, E, X

F = OB(
    "sympy.polys.polyclasses.DMF",
    (
        [X("QQ", "1/3"), X("QQ", "2/5"), X("QQ", "7")],
        [X("QQ", "1"), X("QQ", "1")],
    ),
    D("QQ"),
)
CASES = [
    ("DMFsubs", [E("x**2"), None], {}),
    ("DMFsubs", [3, None, True], {}),
]
for numerical in [False, True]:
    for point in [
        E("0"),
        E("2"),
        E("1/3"),
        E("x"),
        1.25,
        E("-1"),
        False,
        X(DP("QQ", "t"), "t"),
        X("RR", "1.25"),
    ]:
        CASES.append(("DMFsubs", [F, point, numerical], {}))

CONSTANT = OB("sympy.polys.polyclasses.DMF", ([1], [1]), D("QQ"))
for numerical in [False, True]:
    CASES.append(("DMFsubs", [CONSTANT, 1.25, numerical], {}))

SYMBOLIC = OB(
    "sympy.polys.polyclasses.DMF",
    (
        [X("EX", "u")],
        [X("EX", "1")],
    ),
    D("EX"),
)
CASES.append(("DMFsubs", [SYMBOLIC, E("2"), False], {}))
CASES.append(("DMFsubs", [SYMBOLIC, E("2"), True], {}))

CONSTANT_ZZ = OB("sympy.polys.polyclasses.DMF", ([1], [1]), D("ZZ"))
for numerical in [False, True]:
    CASES.append(("DMFsubs", [CONSTANT_ZZ, 1.25, numerical], {}))

# DMP-valued arithmetic is not flattened into expressions by the source.
CASES.append(("DMFsubs", [CONSTANT, DMPV([1, 1], "QQ"), False], {}))

# Actual DMF slots are mutable; public sympify must not flatten list/Boolean
# coefficients into an expression-only mathematical profile.
for coefficient in [True, [1, 2]]:
    edited = OB("sympy.polys.polyclasses.DMF", ([1], [1]), D("QQ"), num=[coefficient])
    CASES.append(("DMFsubs", [edited, 2, True], {}))

# The actual mutable source polynomial owner must work too, not just a sealed
# canonical domain element with the same printed mathematical expression.
for entries in [{(1,): X("QQ", "1")}, {(1,): X("QQ", "1"), (0,): X("QQ", "1")}]:
    point = OB("sympy.polys.rings.PolyElement", RG("QQ[t]"), entries)
    for numerical in [False, True]:
        CASES.append(("DMFsubs", [F, point, numerical], {}))
