"""Insertion order, duplicate keys, empty sets and ordinary owner construction."""

from _native_case_types import OB

KEY = "sympy.core.containers.OrderedSet"
CASES = [
    ("OrderedSet.__init__", [OB(KEY), [3, 1, 3, 2]], {}),
    ("OrderedSet.__init__", [OB(KEY), None], {}),
    ("OrderedSet.__len__", [OB(KEY, [3, 1, 3, 2])], {}),
    ("OrderedSet.__contains__", [OB(KEY, [3, 1, 3, 2]), 1], {}),
    ("OrderedSet.__contains__", [OB(KEY, [3, 1, 3, 2]), 4], {}),
    ("OrderedSet.add", [OB(KEY, [3, 1]), 2], {}),
    ("OrderedSet.add", [OB(KEY, [3, 1]), 1], {}),
    ("OrderedSet.discard", [OB(KEY, [3, 1]), 3], {}),
    ("OrderedSet.pop", [OB(KEY, [3, 1, 2])], {}),
    ("OrderedSet.pop", [OB(KEY, [3, 1, 2]), False], {}),
    ("OrderedSet.pop", [OB(KEY)], {}),
    ("OrderedSet.pop", [OB(KEY, map={1: None})], {}),
    ("OrderedSet.__iter__", [OB(KEY, [3, 1, 3, 2])], {}),
    ("OrderedSet.__iter__", [OB(KEY)], {}),
    ("OrderedSet.__repr__", [OB(KEY, [3, 1, 3, 2])], {}),
    ("OrderedSet.__repr__", [OB(KEY)], {}),
    ("OrderedSet.intersection", [OB(KEY, [3, 1, 3, 2]), [2, 3]], {}),
    ("OrderedSet.difference", [OB(KEY, [3, 1, 3, 2]), [2, 3]], {}),
    ("OrderedSet.update", [OB(KEY, [3, 1]), [1, 4, 5]], {}),
]
