"""Calculus rules over real tokens and structured constructor arguments."""

from _native_case_types import LT, RO, E, T


def token(kind, value):
    return RO("lark.Token", type=T(kind), value=T(value))


CASES = [
    (
        "TransformToSymPyExpr.normal_integral",
        [LT(), [T("int"), token("DIFFERENTIAL_SYMBOL", "d"), E("x")]],
        {},
    ),
    (
        "TransformToSymPyExpr.normal_integral",
        [LT(), [T("int"), T("_"), 0, T("^"), 1, E("x**2"), T("d"), E("x")]],
        {},
    ),
    ("TransformToSymPyExpr.normal_integral", [LT(), [T("int"), E("x")]], {}),
    (
        "TransformToSymPyExpr.normal_integral",
        [LT(), [T("int"), T("_"), None, T("d"), E("x")]],
        {},
    ),
    ("TransformToSymPyExpr.normal_integral", [LT(), [T("int"), T("_")]], {}),
    ("TransformToSymPyExpr.normal_integral", [LT(), [T("int"), T("d"), T("x")]], {}),
    (
        "TransformToSymPyExpr.group_curly_parentheses_int",
        [LT(), [T("{"), E("x"), T("}")]],
        {},
    ),
    (
        "TransformToSymPyExpr.group_curly_parentheses_int",
        [LT(), [T("{"), E("x**2"), E("x"), T("}")]],
        {},
    ),
    (
        "TransformToSymPyExpr.special_fraction",
        [LT(), [T("frac"), (1, E("x")), E("x**2")]],
        {},
    ),
    (
        "TransformToSymPyExpr.special_fraction",
        [LT(), [T("frac"), (1, 2, 3), E("x")]],
        {},
    ),
    (
        "TransformToSymPyExpr.integral_with_special_fraction",
        [LT(), [T("int"), (E("1/x"), E("x"))]],
        {},
    ),
    (
        "TransformToSymPyExpr.integral_with_special_fraction",
        [LT(), [T("int"), T("_"), 0, T("^"), 1, (1, E("x"))]],
        {},
    ),
    (
        "TransformToSymPyExpr.group_curly_parentheses_special",
        [LT(), [T("_"), T("{"), E("k"), T("="), 1, T("}"), T("^"), 5]],
        {},
    ),
    (
        "TransformToSymPyExpr.summation",
        [LT(), [T("sum"), (E("k"), 1, 5), E("k**2")]],
        {},
    ),
    ("TransformToSymPyExpr.summation", [LT(), [T("sum"), 0, E("k")]], {}),
    ("TransformToSymPyExpr.product", [LT(), [T("prod"), (E("k"), 1, 5), E("k")]], {}),
    (
        "TransformToSymPyExpr.limit_dir_expr",
        [LT(), [0, token("CARET", "^"), token("PLUS", "+")]],
        {},
    ),
    (
        "TransformToSymPyExpr.limit_dir_expr",
        [LT(), [0, T("^"), T("{"), T("-"), T("}")]],
        {},
    ),
    (
        "TransformToSymPyExpr.group_curly_parentheses_lim",
        [LT(), [T("{"), E("x"), T("to"), (0, T("+")), T("}")]],
        {},
    ),
    (
        "TransformToSymPyExpr.group_curly_parentheses_lim",
        [LT(), [T("{"), E("x"), T("to"), E("oo"), T("}")]],
        {},
    ),
    (
        "TransformToSymPyExpr.limit",
        [LT(), [T("lim"), T("_"), (E("x"), 0, T("+")), E("sin(x)/x")]],
        {},
    ),
    (
        "TransformToSymPyExpr.limit",
        [LT(), [T("lim"), T("_"), (E("x"), 0, 0), E("sin(x)/x")]],
        {},
    ),
    ("TransformToSymPyExpr.differential", [LT(), [T("d"), E("x")]], {}),
    (
        "TransformToSymPyExpr.derivative",
        [LT(), [T("d"), T("{"), 1, T("}"), T("/"), E("x"), E("sin(x)")]],
        {},
    ),
    (
        "TransformToSymPyExpr.derivative",
        [LT(), [T("d"), T("{"), 1, T("}"), T("/"), (E("x"), 2), E("sin(x)")]],
        {},
    ),
]
