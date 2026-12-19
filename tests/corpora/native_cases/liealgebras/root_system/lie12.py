"""Retained child dispatch and row iteration."""

from _native_case_types import ST, T

CASES = []
for spec in ("A3", "B2", "C3", "D4", "E6", "F4", "G2"):
    receiver = ST("liealgebras.root_system.RootSystem", T(spec))
    CASES += [
        ("RootSystem.simple_roots", [receiver], {}),
        ("RootSystem.add_simple_roots", [receiver, 1, 2], {}),
    ]
