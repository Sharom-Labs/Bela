"""Resolvent helper functions without compiled-lambda or cached-root state."""

from _native_case_types import E, T

CASES = [("s_vars", [n], {}) for n in (0, 1, 5, -2, True, 2.5, E("Integer(3)"))]
for text in (
    T(""),
    T("x + y + z"),
    T("αβ γδ εζ"),
    T("a\nb cd ef"),
    [T("a"), T(" "), T("b")],
):
    for width in (-1, 0, 2, 3, 80, 2.5):
        CASES.append(("wrap", [text], {"width": width}))
CASES.extend(
    [
        ("wrap", [T("abcdef")], {"width": None}),
        ("wrap", [T("a b")], {"width": None}),
        ("wrap", [[T("a"), 2]], {}),
        ("wrap", [None], {}),
    ]
)
