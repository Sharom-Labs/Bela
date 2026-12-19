"""Raw matrix slice composition, integer fast path and protocol errors."""

from _native_case_types import E

OP = "slice_of_slice"
CASES = [
    (OP, [(0, 10, 1), (2, 5, 1)], {}),
    (OP, [(1, 20, 2), (2, 5, 3)], {}),
    (OP, [(10, 0, -1), (2, 5, -2)], {}),
    (OP, [(0, 10, 0), (2, 5, 1)], {}),
    (OP, [(0, 10, 1), (2, 11, 1)], {}),
    (OP, [(0.5, 10.0, 1.5), (2, 5, 1)], {}),
    (OP, [E("Tuple(0, 10, 1)"), E("Tuple(2, 5, 1)")], {}),
    (OP, [(0, 10), (2, 5, 1)], {}),
    (OP, [(0, 10, 1), (2, 5, 1, 0)], {}),
]
