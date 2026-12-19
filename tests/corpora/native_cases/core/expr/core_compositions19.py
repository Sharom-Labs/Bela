"""Number's thin sort-key tuple composition and missing class-key errors."""

from _native_case_types import E, T

CASES = [
    ("Number.sort_key", [E(value)], {})
    for value in [
        "0",
        "1",
        "-2",
        "Rational(2,3)",
        "Float('0.1')",
        "oo",
    ]
]
CASES.extend(
    [
        ("Number.sort_key", [E("Rational(2,3)"), T("rev-lex")], {}),
        ("Number.sort_key", [E("1")], {"unexpected": 1}),
    ]
)

CASES.extend(
    [
        ("NaN.sort_key", [E("nan")], {}),
    ]
)
