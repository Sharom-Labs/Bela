"""Token-based matrix marks and log grammar, with real C-owned tokens."""

from _native_case_types import LT, RO, E, M, T


def token(kind, value):
    return RO("lark.Token", type=T(kind), value=T(value))


A = E("MatrixSymbol('A', 2, 2)")
CASES = [
    ("TransformToSymPyExpr.matrix_prime", [LT(), [A, token("PRIMES", "'")]], {}),
    ("TransformToSymPyExpr.matrix_prime", [LT(), [A, token("PRIMES", "''")]], {}),
    ("TransformToSymPyExpr.matrix_prime", [LT(), [E("x"), token("PRIMES", "'")]], {}),
    ("TransformToSymPyExpr.superscript", [LT(), [A, T("^"), E("T")]], {}),
    ("TransformToSymPyExpr.superscript", [LT(), [A, T("^"), E("H")]], {}),
    (
        "TransformToSymPyExpr.superscript",
        [LT(), [A, T("^"), token("CMD_PRIME", r"\prime")]],
        {},
    ),
    ("TransformToSymPyExpr.superscript", [LT(), [A, T("^"), token("STARS", "**")]], {}),
    (
        "TransformToSymPyExpr.superscript",
        [LT(), [M("((1, 2), (3, 4))"), T("^"), token("STARS", "**")]],
        {},
    ),
    ("TransformToSymPyExpr.superscript", [LT(), [E("x"), T("^"), 2]], {}),
    (
        "TransformToSymPyExpr.superscript",
        [LT(), [E("x"), T("^"), token("STARS", "*")]],
        {},
    ),
    ("TransformToSymPyExpr.log", [LT(), [token("FUNC_LG", "lg"), E("x")]], {}),
    ("TransformToSymPyExpr.log", [LT(), [token("FUNC_LN", "ln"), E("x")]], {}),
    ("TransformToSymPyExpr.log", [LT(), [token("FUNC_LOG", "log"), E("x")]], {}),
    ("TransformToSymPyExpr.log", [LT(), [token("FUNC_LOG", "log"), T("_"), 2, 8]], {}),
    ("TransformToSymPyExpr.determinant", [LT(), [T("det"), M("((1, 2), (3, 4))")]], {}),
    ("TransformToSymPyExpr.determinant", [LT(), [T("det"), A]], {}),
    ("TransformToSymPyExpr.determinant", [LT(), [T("det"), E("x")]], {}),
    ("TransformToSymPyExpr.trace", [LT(), [T("trace"), M("((1, 2), (3, 4))")]], {}),
    ("TransformToSymPyExpr.trace", [LT(), [T("trace"), A]], {}),
    (
        "TransformToSymPyExpr.trace",
        [LT(), [T("trace"), M("((1, 2, 3), (4, 5, 6))")]],
        {},
    ),
    (
        "TransformToSymPyExpr.determinant",
        [
            LT(),
            [
                T("begin"),
                RO(
                    "lark.Tree",
                    data=T("matrix_body"),
                    children=[RO("lark.Tree", data=T("matrix_row"), children=[2])],
                ),
                T("end"),
            ],
        ],
        {},
    ),
]
