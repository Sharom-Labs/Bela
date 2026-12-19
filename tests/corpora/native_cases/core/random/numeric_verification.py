"""Numerical verification with deterministic intervals and errors."""

from _native_case_types import E, T

CASES = [
    ("verify_numerically", [E("sin(x)**2 + cos(x)**2"), 1, E("x")], {}),
    ("verify_numerically", [E("x + y"), E("y + x")], {}),
    ("verify_numerically", [1, 2], {}),
    ("verify_numerically", [0, 0], {}),
    (
        "verify_numerically",
        [E("x"), E("x + 1"), E("x")],
        {"a": 1, "b": 0, "c": 1, "d": 0},
    ),
    ("verify_numerically", [E("x"), E("x + 1/1000"), E("x")], {"tol": 0.01}),
    ("verify_numerically", [E("x"), E("x + 1/1000"), E("x")], {"tol": 0.000001}),
    ("verify_numerically", [E("x"), E("x"), [E("x"), E("x")]], {}),
    ("verify_numerically", [E("x"), E("x"), 3], {}),
    ("verify_numerically", [E("x"), E("x"), E("x")], {"a": T("bad")}),
    ("verify_numerically", [E("x"), E("x"), E("x")], {"b": T("bad")}),
    ("verify_numerically", [E("x"), E("x"), E("x")], {"tol": T("bad")}),
    ("verify_numerically", [E("x"), E("x"), []], {}),
]
