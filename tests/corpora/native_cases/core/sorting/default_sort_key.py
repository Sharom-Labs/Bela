"""Canonical keys for expressions, scalar values and native containers."""

from _native_case_types import FH, E, T

CASES = [
    ("default_sort_key", [item], {})
    for item in (
        FH("f(x)"),
        T("1"),
        T("x + 1"),
        E("S.One"),
        2,
        -3,
        2.5,
        True,
        False,
        None,
        E("Rational(2, 3)"),
        E("x"),
        E("x + 1"),
        E("sin(x)"),
        E("x**2"),
        E("Tuple(x, 1)"),
        [],
        (),
        [2, 1],
        (T("b"), T("a")),
        {T("b"): 2, T("a"): 1},
        {2, 1},
        [E("x"), [T("z"), E("Rational(1, 2)")]],
    )
]
CASES.extend(
    [
        ("default_sort_key", [E("x + 1")], {"order": None}),
        ("default_sort_key", [E("x")], {"order": T("lex")}),
        ("default_sort_key", [[1, 2]], {"order": T("lex")}),
    ]
)
