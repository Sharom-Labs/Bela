"""Public lambda predicate: portable non-FunctionType operands and binding errors."""

from _native_case_types import E, M, T

CASES = [
    ("isLambda", [value], {})
    for value in (
        None,
        False,
        True,
        0,
        1,
        -1,
        1.5,
        T("<lambda>"),
        T("named"),
        (),
        [],
        {},
        E("x"),
        E("sin(x)"),
        E("Lambda(x, x)"),
        M("[[1]]"),
    )
]
CASES.extend(
    [
        ("isLambda", [], {}),
        ("isLambda", [None, None], {}),
        ("isLambda", [], {"bad": 1}),
        ("isLambda", [], {"v": None}),
    ]
)
