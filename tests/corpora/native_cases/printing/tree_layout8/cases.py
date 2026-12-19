"""Text-only tree layout with exact scalar, empty and invalid operands."""

from _native_case_types import T

CASES = [
    ("pprint_nodes", [v], {})
    for v in [
        [],
        (),
        None,
        False,
        0,
        [T("a"), T("b1\nb2"), T("c")],
        [T("a\n\nb")],
        (T("first"), T("last\nline\n")),
        T("abc"),
        [1],
        [True],
    ]
]
