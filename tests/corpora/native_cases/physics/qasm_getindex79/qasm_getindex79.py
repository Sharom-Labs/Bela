"""Live index helper on canonical sequence data and rejection paths."""

from _native_case_types import E, T

CASES = [
    ("get_index", [target, labels], {})
    for target, labels in (
        (T("q0"), [T("q0"), T("q1")]),
        (T("q1"), (T("q0"), T("q1"))),
        (T("q0"), [T("q0"), T("q0")]),
        (E("x"), [E("x"), E("y")]),
        (T("b"), T("αb")),
        (T(""), T("αb")),
        (T("missing"), []),
        (T("missing"), ()),
        (T("z"), T("abc")),
        (1, T("abc")),
        (T("q0"), None),
    )
]
