"""Stable factory binding errors; callable behavior has a dedicated C client."""

from _native_case_types import C

CASES = [
    ("Predicate.register_many", [C("assumptions.assume.Predicate")], {"cls": value})
    for value in [None, 1]
]
