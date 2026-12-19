"""Reviewed shared-API cases: physics."""

from _native_case_types import (
    C,
    E,
    T,
)

CASES = [
    ("qapply", [E("x*y")], {}),
    ("qapply", [E("2")], {"dagger": True}),
    ("qapply", [], {}),
    ("qapply", [None], {}),
    ("qapply", [T("x")], {}),
    ("couple", [E("x")], {}),
    ("couple", [E("x"), E("y"), E("z")], {}),
    ("uncouple", [E("x")], {}),
    ("uncouple", [E("x")], {"jn": None}),
    # Round 10B: dynamicsymbols, linsolve, Expr.as_independent, fu rules,
    # domain element shortcuts.
    ("dynamicsymbols", [T("q1")], {}),
    ("dynamicsymbols", [T("q1 q2")], {}),
    ("dynamicsymbols", [T("q1"), 1], {}),
    ("dynamicsymbols", [T("q1:3"), 2], {}),
    ("dynamicsymbols", [T("q")], {"real": True}),
    ("dynamicsymbols", [T("q4,q5")], {"commutative": False}),
    ("dynamicsymbols", [T("q"), -1], {}),
    ("dynamicsymbols", [T("q"), T("1")], {}),
    ("dynamicsymbols", [T("q")], {"cls": C("Symbol")}),
    ("dynamicsymbols", [[T("a"), T("b")]], {}),
    ("dynamicsymbols", [T("")], {}),
]
