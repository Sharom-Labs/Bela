"""Native implementation helper: iterable order, duplicates and rejection."""

from _native_case_types import T

CASES = [
    ("qasm.get_indices", [targets, labels], {})
    for targets, labels in (
        ([T("q0"), T("q1")], [T("q0"), T("q1")]),
        ((T("q1"), T("q0"), T("q1")), [T("q0"), T("q1")]),
        (T("αb"), T("αb")),
        ([], None),
        ((), []),
        ([T("missing")], []),
        (None, []),
        ([1], T("abc")),
    )
]
