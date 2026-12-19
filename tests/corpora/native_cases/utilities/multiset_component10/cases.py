"""Slot-backed component fixtures use only general object construction."""

from _native_case_types import OB

KEY = "sympy.utilities.enumerative.PartComponent"
CASES = [
    ("PartComponent.__repr__", [OB(KEY, c=c, u=u, v=v)], {})
    for c, u, v in [(0, 0, 0), (2, 4, 3), (-1, -2, -3)]
]
CASES += [
    ("PartComponent." + method, [OB(KEY, c=1, u=2, v=3), other], {})
    for method in ["__eq__", "__ne__"]
    for other in [OB(KEY, c=1, u=2, v=3), OB(KEY, c=1, u=2, v=2), None]
]
