"""Positive-root families over retained portable rows."""

from _native_case_types import ST

CASES = [
    (
        f"Type{series}.positive_roots",
        [ST(f"liealgebras.type_{series.lower()}.Type{series}", rank)],
        {},
    )
    for series, rank in (
        ("A", 1),
        ("A", 3),
        ("A", 4),
        ("B", 2),
        ("B", 3),
        ("C", 3),
        ("C", 4),
        ("D", 3),
        ("D", 4),
    )
]
