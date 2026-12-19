"""Borrowed coefficients and structural polynomial container copies."""

from _native_case_types import E, T

CASES = []
for f in (
    [],
    (),
    [1, 2],
    [0, 0, 1, 2],
    [0, 0, 0],
    (0, 0, 1),
    (E("x"), E("y")),
    T("abc"),
    None,
    17,
):
    for name in ("dup_strip", "gf_strip", "dup_copy"):
        CASES.append((name, [f], {}))
for f, u in (
    ([1, 2], 0),
    ((1, 2), 0),
    ([[1, 2], [3]], 1),
    ([[[1]], [[2, 3]]], 2),
    ([], 4),
    ([[]], -1),
    ([], 1.5),
    ([1, 2], None),
    ([1, 2], False),
    ([[1]], True),
    ([1], 1),
):
    CASES.append(("dmp_copy", [f, u], {}))
