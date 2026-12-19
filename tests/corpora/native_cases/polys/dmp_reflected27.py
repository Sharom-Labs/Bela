"""Reflected division uses existing dense polynomial arithmetic kernels."""

from _native_case_types import DMPV, E

CASES = [
    ("DMP.__rtruediv__", [DMPV([2], "QQ"), 1], {}),
    ("DMP.__rtruediv__", [DMPV([1, 0]), DMPV([1, 0, 0])], {}),
    ("DMP.__rtruediv__", [DMPV([2], "QQ"), E("x")], {}),
    ("DMP_Python._one", [DMPV([2], "QQ")], {}),
    ("DMP_Python._one", [DMPV([[2]], "QQ", 1)], {}),
    ("DMP._one", [None], {}),
]
