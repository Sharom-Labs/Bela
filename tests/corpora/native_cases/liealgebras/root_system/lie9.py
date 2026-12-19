"""Simple-root branches and native bound-method composition."""

from _native_case_types import ST

CASES = [
    (
        f"Type{series}.simple_root",
        [ST(f"liealgebras.type_{series.lower()}.Type{series}", rank), i],
        {},
    )
    for series, rank in (("A", 3), ("B", 3), ("C", 3), ("D", 4), ("E", 6), ("F", 4))
    for i in (0, 1, 2, 3, 4, 7, 8, -1, True, 1.0, 2.5, 10**100)
]
CASES.extend(
    [
        ("TypeA.highest_root", [ST("liealgebras.type_a.TypeA", 3)], {}),
        ("TypeA.highest_root", [None], {}),
        ("TypeA.simple_root", [None, 1], {}),
        ("TypeE.simple_root", [None, 1], {}),
        ("TypeF.simple_root", [None, 3], {}),
    ]
)
