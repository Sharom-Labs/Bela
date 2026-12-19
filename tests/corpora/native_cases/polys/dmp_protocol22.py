"""Source numeric descriptors on actual dense polynomial values."""

from _native_case_types import DMPV

P = DMPV([1, 2, 3], "QQ")
CASES = [
    ("DMP.__neg__", [P], {}),
    ("DMP.__neg__", [DMPV([], "QQ")], {}),
    ("DMP.__neg__", [DMPV([[1], [2, 0]], "QQ", 1)], {}),
    ("DMP.__pow__", [P, 2], {}),
    ("DMP.__pow__", [P, 0], {}),
    ("DMP.__pow__", [P, -1], {}),
]
