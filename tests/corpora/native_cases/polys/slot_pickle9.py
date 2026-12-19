"""Slotted state dictionaries are ordinary shared data in both adapters."""

from _native_case_types import OB, ST, D

F = OB("sympy.polys.polyclasses.DMF", ([1, 0], [1, 1]), D("ZZ"))
CASES = [
    ("PicklableWithSlots.__getstate__", [F], {}),
    (
        "PicklableWithSlots.__setstate__",
        [F, ST("PicklableWithSlots.__getstate__", F)],
        {},
    ),
]
