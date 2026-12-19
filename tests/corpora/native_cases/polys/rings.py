"""Reviewed shared-API cases: polys/rings."""

from _native_case_types import (
    D,
    E,
    T,
)

CASES = [
    # round 7A: rings and fields
    ("ring", [T("x,y"), D("ZZ")], {}),
    ("ring", [T("x"), T("QQ")], {}),
    ("ring", [[E("x"), E("y")], D("QQ")], {}),
    ("ring", [T("x"), 5], {}),
    ("ring", [5, D("ZZ")], {}),
    ("ring", [T("x"), D("ZZ[x]")], {}),
    ("ring", [T("x,y"), D("ZZ")], {"order": T("grlex")}),
    ("ring", [T(""), D("ZZ")], {}),
    ("xring", [T("x,y"), D("ZZ")], {}),
    ("xring", [[T("a"), T("b")], D("QQ")], {}),
    ("field", [T("x,y"), D("ZZ")], {}),
    ("xfield", [T("x"), D("QQ")], {}),
]
