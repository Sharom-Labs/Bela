"""Geometric optics deferred only for a small performance regression."""

from _native_case_types import E

CASES = [
    ("geometric_conj_ab", [E("a"), E("b")], {}),
    ("geometric_conj_ab", [E("oo"), 3], {}),
    ("geometric_conj_ab", [3, E("oo")], {}),
    ("geometric_conj_ab", [3, -3], {}),
    ("geometric_conj_af", [E("a"), E("f")], {}),
    ("geometric_conj_af", [E("oo"), 3], {}),
    ("geometric_conj_af", [3, 3], {}),
    ("geometric_conj_af", [], {"a": 3, "f": 2}),
]
