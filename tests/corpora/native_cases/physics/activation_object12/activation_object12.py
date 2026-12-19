"""Abstract activation pass bodies and explicit base calls on primitive values."""

from _native_case_types import T

CASES = [
    (f"ActivationBase.{method}", [receiver, *args], {})
    for method, args in (
        ("__init__", [T("name")]),
        ("with_defaults", [T("name")]),
        ("rhs", []),
        ("__eq__", [None]),
        ("__repr__", []),
    )
    for receiver in (None, 42, True, T("text"), [], {}, (1,))
]
