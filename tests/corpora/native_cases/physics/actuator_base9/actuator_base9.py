"""Abstract pass bodies and primitive metadata without a Python runtime."""

from _native_case_types import T

CASES = [
    (f"ActuatorBase.{method}", [value], {})
    for method in ("__init__", "to_loads", "__repr__")
    for value in (None, 42, True, T("text"), [], {}, (1,))
]
