"""Actual owned mutable matrices exercise the default Rust spectral path."""

from _native_case_types import MM, E

CASES = [
    ("Density.entropy", [value], {})
    for value in (
        MM("((1,),)"),
        MM("((1/2,0),(0,1/2))"),
        MM("((1/3,0),(0,2/3))"),
        MM("((1/2,1/4),(1/4,1/2))"),
        MM("((1/2,I/4),(-I/4,1/2))"),
        MM("((1,2,3),(4,5,6))"),
        E("ImmutableMatrix(((1,0),(0,1)))"),
        E("x"),
        None,
        3,
    )
]
CASES += [("Density.entropy", [], {}), ("Density.entropy", [None], {"extra": True})]
