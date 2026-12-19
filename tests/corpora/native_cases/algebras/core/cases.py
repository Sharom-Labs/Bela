"""Reviewed shared-API cases: algebras."""

from _native_case_types import (
    E,
)

CASES = [
    ("Quaternion.diff", [E("Quaternion(x**2, x*y, sin(x), 1)"), E("x")], {}),
    ("Quaternion.diff", [E("Quaternion(x**2, x*y, sin(x), 1)"), E("x"), 2], {}),
    (
        "Quaternion.diff",
        [E("Quaternion(x**2, x*y, sin(x), 1)"), E("x")],
        {"evaluate": False},
    ),
    ("Quaternion.diff", [E("Quaternion(x, y, 1, 2)"), E("y"), E("x")], {}),
]
