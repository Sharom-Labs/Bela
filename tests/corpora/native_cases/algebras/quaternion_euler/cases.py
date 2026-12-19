"""Euler construction and sequence validation, including validation precedence."""

from _native_case_types import C, E, T

CASES = [
    (
        "Quaternion.from_euler",
        [
            C("Quaternion"),
            angles,
            T(sequence) if isinstance(sequence, str) else sequence,
        ],
        {},
    )
    for angles, sequence in [
        ([E("pi/2"), 0, 0], "xyz"),
        ([0, E("pi/2"), E("pi")], "zyz"),
        ([0, E("pi/2"), E("pi")], "ZYZ"),
        ([0, 0, 0], "xyz"),
        ([E("pi/3"), E("pi/2"), E("pi/4")], "XYZ"),
        ([E("pi/3"), E("pi/2"), E("pi/4")], "zxy"),
        ([0.25, 0.5, 0.75], "xyz"),
        ([E("a"), 0, E("a")], "xyx"),
        ([0, 0], "bad"),
        ([0, 0, 0], "xxz"),
        ([0, 0, 0], "xYz"),
        ([0, 0, 0], "xbz"),
        ([0, 0, 0], 1),
    ]
]
CASES += [
    ("_is_extrinsic", [T(sequence) if isinstance(sequence, str) else sequence], {})
    for sequence in [
        "xyz",
        "ZYZ",
        "xzx",
        "XZY",
        "xy",
        "",
        "xxz",
        "xYz",
        "xbz",
        "ǅXY",
        "İXY",
        "XΣΣ",
        "ΣΣX",
        "ΣΣ1",
        "X\ua7ce\ua7cf",
        "1xy",
        1,
        None,
        ["x", "y", "z"],
    ]
]
