"""Fortran array builders and intrinsic calls, including optional omissions."""

from _native_case_types import E, T

P = "codegen.fnodes."
CASES = [
    (P + "dimension", [3, 4], {}),
    (P + "dimension", [T(":"), T("*")], {}),
    (P + "dimension", [[1, 5], [2, 8]], {}),
    (P + "dimension", [], {}),
    (P + "dimension", list(range(8)), {}),
    # Symbolic/numeric extents are covered structurally in the Python tests:
    # the reference Attribute printer crashes on them inside Variable.
    (P + "array", [T("a"), [T("*")]], {"type": E("float64")}),
    (P + "array", [T("a"), [T("*")], T("in")], {"type": E("integer")}),
    (P + "array", [E("Symbol('a')"), [T("*")]], {"value": 1}),
    (P + "array", [T("a"), [T("*")], T("invalid")], {"type": E("real")}),
    (P + "bind_C", [], {}),
    (P + "bind_C", [T("entry")], {}),
    (P + "bind_C", [0], {}),
    (P + "bind_C", [2], {}),
    (P + "allocated", [T("a")], {}),
    (P + "allocated", [E("Symbol('a')")], {}),
    (P + "shape", [T("a")], {}),
    (P + "shape", [T("a")], {"kind": 8}),
    (P + "reshape", [T("a"), E("Symbol('dims')")], {}),
    (
        P + "reshape",
        [T("a"), E("Symbol('dims')")],
        {"pad": E("Symbol('pad')"), "order": E("Symbol('order')")},
    ),
]
for name in ("size", "lbound", "ubound"):
    CASES.extend(
        [
            (P + name, [T("a")], {}),
            (P + name, [E("Symbol('a')"), 2], {}),
            (P + name, [T("a"), 2, 8], {}),
        ]
    )
