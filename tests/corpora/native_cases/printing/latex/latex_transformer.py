"""Stateless Lark rule cases: native token lists, no parse-tree codec."""

from _native_case_types import LT, RO, E, M, T

CASES = [
    (
        "TransformToSymPyExpr.matrix",
        [
            LT(),
            [
                T("begin"),
                RO(
                    "lark.Tree",
                    data=T("matrix_body"),
                    children=[RO("lark.Tree", data=T("matrix_row"), children=[1])],
                    meta=RO("lark.tree.Meta", empty=False, line=7, end_pos=11),
                ),
                T("end"),
            ],
        ],
        {},
    ),
    (
        "TransformToSymPyExpr.CMD_INFTY",
        [LT(), RO("lark.Token", type=T("CMD_INFTY"), value=T(r"\infty"))],
        {},
    ),
    (
        "TransformToSymPyExpr.GREEK_SYMBOL_WITH_PRIMES",
        [
            LT(),
            RO("lark.Token", type=T("GREEK_SYMBOL_WITH_PRIMES"), value=T(r"\varphi''")),
        ],
        {},
    ),
    (
        "TransformToSymPyExpr.LATIN_SYMBOL_WITH_LATIN_SUBSCRIPT",
        [
            LT(),
            RO(
                "lark.Token",
                type=T("LATIN_SYMBOL_WITH_LATIN_SUBSCRIPT"),
                value=T("x_{ab}"),
            ),
        ],
        {},
    ),
    (
        "TransformToSymPyExpr.GREEK_SYMBOL_WITH_LATIN_SUBSCRIPT",
        [
            LT(),
            RO(
                "lark.Token",
                type=T("GREEK_SYMBOL_WITH_LATIN_SUBSCRIPT"),
                value=T(r"\varphi_i"),
            ),
        ],
        {},
    ),
    (
        "TransformToSymPyExpr.LATIN_SYMBOL_WITH_GREEK_SUBSCRIPT",
        [
            LT(),
            RO(
                "lark.Token",
                type=T("LATIN_SYMBOL_WITH_GREEK_SUBSCRIPT"),
                value=T(r"x_{\vartheta}"),
            ),
        ],
        {},
    ),
    (
        "TransformToSymPyExpr.GREEK_SYMBOL_WITH_GREEK_SUBSCRIPT",
        [
            LT(),
            RO(
                "lark.Token",
                type=T("GREEK_SYMBOL_WITH_GREEK_SUBSCRIPT"),
                value=T(r"\varphi_\vartheta"),
            ),
        ],
        {},
    ),
    (
        "TransformToSymPyExpr.number",
        [LT(), [RO("lark.Token", type=T("CMD_IMAGINARY_UNIT"), value=T("i"))]],
        {},
    ),
    (
        "TransformToSymPyExpr.number",
        [LT(), [RO("lark.Token", type=T("NUMBER"), value=T("12345678901234567890"))]],
        {},
    ),
    (
        "TransformToSymPyExpr.number",
        [
            LT(),
            [
                RO(
                    "lark.Token",
                    type=T("NUMBER"),
                    value=T("1.2345678901234567890123456789"),
                )
            ],
        ],
        {},
    ),
    (
        "TransformToSymPyExpr.number",
        [LT(), [RO("lark.Token", type=T("NUMBER"), value=T(".25"))]],
        {},
    ),
    (
        "TransformToSymPyExpr.matrix",
        [
            LT(),
            [
                T("begin"),
                RO(
                    "lark.Tree",
                    data=T("matrix_body"),
                    children=[
                        RO(
                            "lark.Tree",
                            data=T("matrix_row"),
                            children=[
                                E("x"),
                                RO(
                                    "lark.Token",
                                    type=T("MATRIX_COL_DELIM"),
                                    value=T("&"),
                                ),
                                2,
                            ],
                        ),
                        RO("lark.Token", type=T("ROW_DELIM"), value=T("\\\\")),
                        RO("lark.Tree", data=T("matrix_row"), children=[3, 4]),
                    ],
                ),
                T("end"),
            ],
        ],
        {},
    ),
    (
        "TransformToSymPyExpr.matrix",
        [
            LT(),
            [T("begin"), RO("lark.Tree", data=T("matrix_body"), children=[]), T("end")],
        ],
        {},
    ),
    (
        "TransformToSymPyExpr.symbol_prime",
        [LT(), [E("x"), RO("lark.Token", type=T("PRIMES"), value=T("''"))]],
        {},
    ),
    ("TransformToSymPyExpr.sin", [LT(), [T("function"), E("x")]], {}),
    ("TransformToSymPyExpr.cos", [LT(), [T("function"), E("x")]], {}),
    ("TransformToSymPyExpr.tan", [LT(), [T("function"), E("x")]], {}),
    ("TransformToSymPyExpr.csc", [LT(), [T("function"), E("x")]], {}),
    ("TransformToSymPyExpr.sec", [LT(), [T("function"), E("x")]], {}),
    ("TransformToSymPyExpr.cot", [LT(), [T("function"), E("x")]], {}),
    ("TransformToSymPyExpr.arcsin", [LT(), [T("function"), E("x")]], {}),
    ("TransformToSymPyExpr.arccos", [LT(), [T("function"), E("x")]], {}),
    ("TransformToSymPyExpr.arctan", [LT(), [T("function"), E("x")]], {}),
    ("TransformToSymPyExpr.arccsc", [LT(), [T("function"), E("x")]], {}),
    ("TransformToSymPyExpr.arcsec", [LT(), [T("function"), E("x")]], {}),
    ("TransformToSymPyExpr.arccot", [LT(), [T("function"), E("x")]], {}),
    ("TransformToSymPyExpr.sinh", [LT(), [T("function"), E("x")]], {}),
    ("TransformToSymPyExpr.cosh", [LT(), [T("function"), E("x")]], {}),
    ("TransformToSymPyExpr.tanh", [LT(), [T("function"), E("x")]], {}),
    ("TransformToSymPyExpr.asinh", [LT(), [T("function"), E("x")]], {}),
    ("TransformToSymPyExpr.acosh", [LT(), [T("function"), E("x")]], {}),
    ("TransformToSymPyExpr.atanh", [LT(), [T("function"), E("x")]], {}),
    ("TransformToSymPyExpr.abs", [LT(), [T("function"), E("x")]], {}),
    ("TransformToSymPyExpr.floor", [LT(), [T("function"), E("x")]], {}),
    ("TransformToSymPyExpr.ceil", [LT(), [T("function"), E("x")]], {}),
    ("TransformToSymPyExpr.conjugate", [LT(), [T("function"), E("x")]], {}),
    ("TransformToSymPyExpr.exponential", [LT(), [T("function"), E("x")]], {}),
    ("TransformToSymPyExpr.sin_power", [LT(), [T("function"), T("^"), 2, E("x")]], {}),
    ("TransformToSymPyExpr.cos_power", [LT(), [T("function"), T("^"), 2, E("x")]], {}),
    ("TransformToSymPyExpr.tan_power", [LT(), [T("function"), T("^"), 2, E("x")]], {}),
    ("TransformToSymPyExpr.csc_power", [LT(), [T("function"), T("^"), 2, E("x")]], {}),
    ("TransformToSymPyExpr.sec_power", [LT(), [T("function"), T("^"), 2, E("x")]], {}),
    ("TransformToSymPyExpr.cot_power", [LT(), [T("function"), T("^"), 2, E("x")]], {}),
    ("TransformToSymPyExpr.min", [LT(), [T("min"), T("("), [3, 1, 2]]], {}),
    ("TransformToSymPyExpr.max", [LT(), [T("min"), T("("), [3, 1, 2]]], {}),
    ("TransformToSymPyExpr.factorial", [LT(), [5, T("!")]], {}),
    ("TransformToSymPyExpr.square_root", [LT(), [T("sqrt"), 4]], {}),
    ("TransformToSymPyExpr.latex_string", [LT(), [E("x")]], {}),
    (
        "TransformToSymPyExpr.group_round_parentheses",
        [LT(), [T("("), E("x"), T(")")]],
        {},
    ),
    (
        "TransformToSymPyExpr.group_square_brackets",
        [LT(), [T("("), E("x"), T(")")]],
        {},
    ),
    (
        "TransformToSymPyExpr.group_curly_parentheses",
        [LT(), [T("("), E("x"), T(")")]],
        {},
    ),
    ("TransformToSymPyExpr.eq", [LT(), [E("x"), T("op"), 2]], {}),
    ("TransformToSymPyExpr.ne", [LT(), [E("x"), T("op"), 2]], {}),
    ("TransformToSymPyExpr.lt", [LT(), [E("x"), T("op"), 2]], {}),
    ("TransformToSymPyExpr.lte", [LT(), [E("x"), T("op"), 2]], {}),
    ("TransformToSymPyExpr.gt", [LT(), [E("x"), T("op"), 2]], {}),
    ("TransformToSymPyExpr.gte", [LT(), [E("x"), T("op"), 2]], {}),
    ("TransformToSymPyExpr.add", [LT(), [E("x"), T("op"), 2]], {}),
    ("TransformToSymPyExpr.sub", [LT(), [E("x"), T("op"), 2]], {}),
    ("TransformToSymPyExpr.mul", [LT(), [E("x"), T("op"), 2]], {}),
    ("TransformToSymPyExpr.div", [LT(), [E("x"), T("op"), 2]], {}),
    ("TransformToSymPyExpr.fraction", [LT(), [T("cmd"), 6, 2]], {}),
    ("TransformToSymPyExpr.binomial", [LT(), [T("cmd"), 6, 2]], {}),
    (
        "TransformToSymPyExpr.multi_letter_symbol",
        [LT(), [T("mathit"), T("{"), T("name"), T("}")]],
        {},
    ),
    ("TransformToSymPyExpr.list_of_expressions", [LT(), [E("x"), E("y")]], {}),
]

# Bounds errors and None/list results use the same values in both adapters.
for _name, _args, _kwargs in CASES[:]:
    CASES.append((_name, [LT(), []], {}))
for _name in ("sin", "cos", "tan", "csc", "sec", "cot"):
    CASES.append(
        (
            f"TransformToSymPyExpr.{_name}_power",
            [LT(), [T("fn"), T("^"), -1, E("x")]],
            {},
        )
    )
CASES.extend(
    [
        (
            "TransformToSymPyExpr.add",
            [LT(), [M("((1,), (2,))"), T("+"), M("((3,), (4,))")]],
            {},
        ),
        (
            "TransformToSymPyExpr.sub",
            [LT(), [M("((1,), (2,))"), T("-"), M("((3,), (4,))")]],
            {},
        ),
        ("TransformToSymPyExpr.mul", [LT(), [2, T("*"), M("((3,), (4,))")]], {}),
        ("TransformToSymPyExpr.div", [LT(), [M("((1,), (2,))"), T("/"), 2]], {}),
        ("TransformToSymPyExpr.div", [LT(), [1, T("/"), M("((1,), (2,))")]], {}),
        ("TransformToSymPyExpr.square_root", [LT(), [T("root"), 3, E("sin(x)")]], {}),
        ("TransformToSymPyExpr.sub", [LT(), [T("-"), 1]], {}),
    ]
)

for _name in ("eq", "ne", "lt", "lte", "gt", "gte"):
    CASES.append((f"TransformToSymPyExpr.{_name}", [LT(), [1, T("relation"), 2]], {}))
