"""Directional scalar angles and source error branches, shared by both adapters."""

from _native_case_types import E

CASES = [
    ("_directional_atan", [E(n), E(d)], {})
    for n, d in (
        ("0", "1"),
        ("1", "0"),
        ("0", "-1"),
        ("-1", "0"),
        ("-1", "1"),
        ("sin(x)", "cos(x)"),
        ("-sin(x)", "cos(x)"),
        ("x", "y"),
        ("1", "x"),
        ("x", "1"),
        ("0", "0"),
    )
] + [("_directional_atan", [None, E("1")], {}), ("_directional_atan", [], {})]
