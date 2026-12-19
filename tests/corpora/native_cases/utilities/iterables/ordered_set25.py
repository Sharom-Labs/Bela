"""Inherited remove: canonical and error cases shared by both adapters."""

from _native_case_types import OB, T

KEY = "sympy.core.containers.OrderedSet"
CASES = [
    ("OrderedSet.remove", [OB(KEY, [3, 1, 2]), 1], {}),
    ("OrderedSet.remove", [OB(KEY, [3, 1, 2]), 4], {}),
    ("OrderedSet.remove", [OB(KEY), T("missing")], {}),
    ("OrderedSet.remove", [OB(KEY, [True]), 1], {}),
    ("OrderedSet.remove", [OB(KEY), []], {}),
    ("OrderedSet.remove", [OB(KEY), (1, [2])], {}),
]
