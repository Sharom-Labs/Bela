"""The source passes a function, not a free group, regardless of arguments."""

from _native_case_types import T

CASES = [
    ("vfp_group", [first, second], {})
    for first in [None, 1, T("ignored"), [], {}, True]
    for second in [None, [], 1]
]
CASES += [("vfp_group", args, {}) for args in [[], [None], [1, 2, 3]]]
