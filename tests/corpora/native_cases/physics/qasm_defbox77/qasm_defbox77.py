"""Unbound diagnostic calls are legal; the receiver is never inspected."""

from _native_case_types import E, T

CASES = [
    ("Qasm.defbox", args, kwargs)
    for args, kwargs in (
        ([None], {}),
        ([None, T("box")], {}),
        ([3, T("box"), 2, E("x")], {}),
        ([T("ignored"), [T("nested"), None]], {}),
        ([], {}),
        ([None], {"unexpected": True}),
        ([], {"self": None}),
    )
]
