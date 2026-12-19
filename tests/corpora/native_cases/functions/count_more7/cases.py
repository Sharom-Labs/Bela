"""Restored multiset derangement dispatcher."""

from _native_case_types import E, T

CASES = (
    [
        ("nD", [T(text)], {})
        for text in (
            "",
            "a",
            "ab",
            "abc",
            "aaabbb",
            "abcddd",
            "1111222233",
            "ααββγγ",
            "😀😀λλ",
        )
    ]
    + [
        ("nD", [], {"n": n})
        for n in (0, 1, 3, 10, False, True, -1, 1.5, E("Integer(3)"))
    ]
    + [
        ("nD", [items], {})
        for items in (
            [1, 2, 2, 3, 3, 3],
            {"a": 2, "b": 2},
            {"a": 0},
            {"a": -1},
            {"a": 1.5},
            [],
            3,
        )
    ]
    + [
        ("nD", [], {"m": items})
        for items in (
            [1, 1, 1],
            [2, 2],
            [1, 2, 3],
            {1: 3},
            {2: 3},
            [0, 0],
            [True, True],
            [-1],
            T("abc"),
        )
    ]
    + [("nD", [T("1111222233"), brute], {}) for brute in (None, True, False)]
    + [("nD", [], {}), ("nD", [T("abc")], {"n": 3})]
)
