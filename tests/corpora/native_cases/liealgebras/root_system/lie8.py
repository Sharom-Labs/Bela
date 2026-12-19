"""Live basic-root list builders across the six declaring series."""

from _native_case_types import ST

CASES = [
    (
        f"Type{series}.basic_root",
        [ST(f"liealgebras.type_{series.lower()}.Type{series}", rank), i, j],
        {},
    )
    for series, rank in (("A", 3), ("B", 3), ("C", 3), ("D", 4), ("E", 6), ("F", 4))
    for i, j in ((0, 1), (-1, 0), (0, 0), (100, 0), (10**100, 0), (1.5, 0))
]
