"""Ordering selectors retain arbitrary index objects and mutable state."""

from _native_case_types import OB, T

CLS = "sympy.polys.orderings._ItemGetter"
F = OB(CLS, (1, 0, -1))
CASES = [
    ("_ItemGetter.__call__", [F, [2, 3, 5]], {}),
    ("_ItemGetter.__call__", [OB(CLS, ()), []], {}),
    ("_ItemGetter.__call__", [OB(CLS, (), seq=(T("x"),)), {T("x"): 7}], {}),
    ("_ItemGetter.__eq__", [F, OB(CLS, (1, 0, -1))], {}),
    ("_ItemGetter.__eq__", [F, OB(CLS, ())], {}),
    ("_ItemGetter.__eq__", [F, 2], {}),
    ("_ItemGetter.__init__", [F, [2, 1]], {}),
]
