"""Explicit tensor algorithms, preserving all four array families."""

from _native_case_types import AV, ST, E, T

CASES = []
for kind in (
    "ImmutableDenseNDimArray",
    "MutableDenseNDimArray",
    "ImmutableSparseNDimArray",
    "MutableSparseNDimArray",
):
    a = AV(
        kind, ("1", "2", "3", "4"), (2, 2), (0, 1, 2, 3) if "Sparse" in kind else None
    )
    CASES.extend(
        [
            ("tensorcontraction", [a, (0, 1)], {}),
            ("tensordiagonal", [a, (0, 1)], {}),
            ("permutedims", [a], {}),
            (
                "permutedims",
                [a],
                {"index_order_old": T("ab"), "index_order_new": T("ba")},
            ),
        ]
    )
CASES.extend(
    [
        ("tensorcontraction", [[[1, 2], [3, 4]], (0, 1)], {}),
        ("tensordiagonal", [[[1, 2], [3, 4]], (0,)], {}),
        ("derive_by_array", [E("x*y"), [E("x"), E("y")]], {}),
        ("derive_by_array", [[E("x**2"), E("x*y")], [E("x"), E("y")]], {}),
        ("derive_by_array", [E("x**2"), E("x")], {}),
        ("derive_by_array", [E("x"), [1]], {}),
    ]
)
x = ST("tensor.array.expressions.array_expressions.ArraySymbol", E("X"), (2, 2))
CASES.append(("tensorcontraction", [x, (0, 1)], {}))
CASES.append(("tensordiagonal", [x, (0, 1)], {}))
CASES.append(("permutedims", [x, [1, 0]], {}))
for kwargs in (
    {"perm": [0, 1], "index_order_old": T("ab")},
    {"index_order_old": T("ab")},
    {"index_order_old": T("a"), "index_order_new": T("ba")},
    {"index_order_old": T("ab"), "index_order_new": T("bc")},
):
    CASES.append(("permutedims", [[[1, 2], [3, 4]]], kwargs))

# TE1 mutable storage regressions; retain canonical API ownership.
CASES += [
    ("permutedims", [AV("MutableSparseNDimArray", ("x", "y"), (2, 2), (3, 0)), [1, 0]], {}),
    ("derive_by_array", [E("MutableDenseNDimArray([x**2, x])"), E("x")], {}),
]
