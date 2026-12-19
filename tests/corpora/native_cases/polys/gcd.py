"""Reviewed shared-API cases: polys/gcd."""

from _native_case_types import (
    DP,
    T,
    X,
)

CASES = []

# PolyElement heuristic/modular GCDs, including zero and domain assertions.
CASES += [
    (name, [X(domain, f), X(domain, g)], {})
    for name, domain in (
        ("heugcd", "ZZ[x]"),
        ("heugcd", "ZZ[x,y]"),
        ("heugcd", "ZZ[x,y,z]"),
        ("modgcd_univariate", "ZZ[x]"),
        ("modgcd_bivariate", "ZZ[x,y]"),
        ("modgcd_multivariate", "ZZ[x,y,z]"),
        ("func_field_modgcd", DP("QQ<sqrt(2)>", "x")),
        ("func_field_modgcd", DP("QQ<sqrt(2)>", "x", "y")),
    )
    for f, g in (
        ("0", "0"),
        ("0", "-2*x+2"),
        ("-2*x+2", "0"),
        ("2", "-4"),
        ("(x-1)**2*(x+2)", "(x-1)*(x+3)"),
        ("3*x**3-3*x", "6*x**2-6"),
    )
]
CASES += [
    (name, [bad, X(domain, "x")], {})
    for name, domain in (
        ("heugcd", "ZZ[x]"),
        ("modgcd_univariate", "ZZ[x]"),
        ("modgcd_bivariate", "ZZ[x,y]"),
        ("modgcd_multivariate", "ZZ[x,y,z]"),
        ("func_field_modgcd", DP("QQ<sqrt(2)>", "x")),
    )
    for bad in (None, 1, 0.5, T("x"))
]
CASES += [
    (name, [X(domain, "x"), X("ZZ[q]", "q")], {})
    for name, domain in (
        ("heugcd", "ZZ[x]"),
        ("modgcd_univariate", "ZZ[x]"),
        ("modgcd_bivariate", "ZZ[x,y]"),
        ("modgcd_multivariate", "ZZ[x,y,z]"),
        ("func_field_modgcd", DP("QQ<sqrt(2)>", "x")),
    )
]
CASES += [
    (name, [X("QQ[x]", "x"), X("QQ[x]", "x")], {})
    for name in (
        "heugcd",
        "modgcd_univariate",
        "modgcd_bivariate",
        "modgcd_multivariate",
        "func_field_modgcd",
    )
]
CASES += [
    ("heugcd", [X("ZZ[x,y]", "(x-y)**2*(x+y+3)"), X("ZZ[x,y]", "(x-y)*(x+2*y)")], {}),
    (
        "heugcd",
        [
            X("ZZ[x,y,z]", "(x-y*z+3)*(x**2*z-y)"),
            X("ZZ[x,y,z]", "(x-y*z+3)*(x+y+z**2)"),
        ],
        {},
    ),
    ("modgcd_univariate", [X("ZZ[x]", "-x**5+3*x-2"), X("ZZ[x]", "x**3-1")], {}),
    (
        "modgcd_bivariate",
        [
            X("ZZ[x,y]", "(x**3*y+7*y**2-2)*(x-y)**3"),
            X("ZZ[x,y]", "(x**3*y+7*y**2-2)*(5*x+2*y)"),
        ],
        {},
    ),
    (
        "modgcd_multivariate",
        [
            X("ZZ[x,y,z]", "(x-y*z+3)*(x**2*z-y)"),
            X("ZZ[x,y,z]", "(x-y*z+3)*(x+y+z**2)"),
        ],
        {},
    ),
    (
        "func_field_modgcd",
        [
            X(DP("QQ<sqrt(2)>", "x"), "x**4-4"),
            X(DP("QQ<sqrt(2)>", "x"), "x**2+2*sqrt(2)*x+2"),
        ],
        {},
    ),
    (
        "func_field_modgcd",
        [
            X(DP("QQ<sqrt(2)>", "x", "y"), "(x+sqrt(2)*y)*(x-y)"),
            X(DP("QQ<sqrt(2)>", "x", "y"), "(x+sqrt(2)*y)*y"),
        ],
        {},
    ),
]
CASES += [
    (name, [X(DP("ZZ"), f), X(DP("ZZ"), g)], {})
    for name in (
        "heugcd",
        "modgcd_univariate",
        "modgcd_bivariate",
        "modgcd_multivariate",
    )
    for f, g in (("0", "0"), ("0", "1"), ("1", "0"), ("1", "1"))
]
CASES += [
    ("modgcd_bivariate", [X("ZZ[x]", f), X("ZZ[x]", g)], {})
    for f, g in (("0", "0"), ("0", "x"), ("x", "0"), ("x", "x"))
]
