"""Reviewed explicit-array functional cases, including real C snapshots."""

from _native_case_types import AV, E

CASES = []
for _kind in (
    "ImmutableDenseNDimArray",
    "ImmutableSparseNDimArray",
    "MutableDenseNDimArray",
    "MutableSparseNDimArray",
):
    _sparse = "Sparse" in _kind
    _array = AV(_kind, ["x**2", "y"], (2,), [0, 1] if _sparse else None)
    _scalar = AV(_kind, ["x"], (), [0] if _sparse else None)
    _empty = AV(_kind, [], (0, 2), [] if _sparse else None)
    CASES.extend(
        [
            ("NDimArray.rank", [_array], {}),
            ("NDimArray.rank", [_scalar], {}),
            ("NDimArray.tolist", [_array], {}),
            ("NDimArray.tolist", [_scalar], {}),
            ("NDimArray.tolist", [_empty], {}),
            ("NDimArray.applyfunc", [_array, E("Lambda(x, x + 1)")], {}),
            ("NDimArray.applyfunc", [_scalar, E("Lambda(x, x)")], {}),
            ("NDimArray.applyfunc", [_array, 7], {}),
            ("NDimArray.diff", [_array, E("x")], {}),
            ("NDimArray.diff", [_array, E("x"), 0], {}),
            ("NDimArray.diff", [_array, (E("x"), 2)], {}),
            ("NDimArray.diff", [_array, E("x"), -1], {}),
            ("NDimArray.diff", [_array], {}),
            ("NDimArray.diff", [_scalar, E("x")], {}),
            ("NDimArray.diff", [_array, E("x")], {"evaluate": False}),
            (
                "NDimArray.diff",
                [_array, AV("ImmutableDenseNDimArray", ["x", "y"], (2,))],
                {},
            ),
        ]
    )
    if _kind.startswith("Mutable"):
        _valueless = AV(_kind, [], (), [] if _sparse else None, True)
        CASES.extend(
            [
                ("NDimArray.rank", [_valueless], {}),
                ("NDimArray.tolist", [_valueless], {}),
                ("NDimArray.diff", [_valueless, E("x")], {}),
            ]
        )

# TE1 mutable storage regressions; retain canonical API ownership.
CASES += [
    ("NDimArray.tolist", [E("MutableDenseNDimArray([[1, 2], [3, 4]])")], {}),
    ("NDimArray.tolist", [AV("MutableSparseNDimArray", ("x", "y"), (3,), (2, 0))], {}),
]
