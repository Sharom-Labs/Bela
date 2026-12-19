"""Counting on integers, sequences and count dictionaries, including boundaries."""

from _native_case_types import T

CASES = []
INPUTS = [
    -3,
    0,
    1,
    3,
    20,
    T(""),
    T("a"),
    T("aab"),
    T("abc"),
    [1, 1, 2],
    {T("a"): 2, T("b"): 1},
    {T("a"): 0, T("b"): 2},
]
for name in ("nC", "nP", "nT"):
    for n in INPUTS:
        for k in (None, -1, 0, 1, 2, 3, 4):
            # One exact generator correction pins the adopted #29119 domain.
            # The focused master tests cover its full input/protocol matrix.
            if name == "nP" and k == -1:
                if n == 3:
                    CASES.append((name, [n, k], {}))
                continue
            # Negative block counts are outside nT's documented domain; its
            # old frontend had distinct iterable/unsigned conversion paths.
            if name == "nT" and k == -1 and not isinstance(n, int):
                continue
            CASES.append((name, [n, k], {}))
            if name != "nT":
                CASES.append((name, [n, k], {"replacement": True}))
