"""Rational's existing exact/unreduced owner through the shared constructor."""

from _native_case_types import C

CASES = [
    ("Rational.from_coprime_ints", [C("Rational"), p, q], {})
    for p, q in (
        (0, 1),
        (1, 1),
        (-1, 1),
        (1, 2),
        (-1, 2),
        (2, 3),
        (-2, 3),
        (3, 2),
        (5, 7),
        (-11, 13),
        (2**130 + 1, 2),
        (1, 2**127),
        (2**128 - 1, 2**127),
        (2, 4),
        (0, 7),
        (6, 9),
        (-7, 11),
        (5, 1),
        (2**100 + 1, 2**101),
    )
]
