"""Actual immutable Rotation instances, created through the quantum constructor."""

from _native_case_types import ST, E

CASES = [
    ("Rotation.matrix_element", [ST("quantum.Rotation", *angles), *numbers], {})
    for angles, numbers in (
        ((0, 0, 0), (1, 0, 1, 0)),
        ((0, 0, 0), (1, 0, 2, 0)),
        ((E("a"), E("b"), E("g")), (E("j"), E("m"), E("jp"), E("mp"))),
        ((E("pi/2"), E("pi/3"), E("pi/4")), (E("1/2"), E("1/2"), E("1/2"), E("-1/2"))),
    )
]
CASES += [
    ("Rotation.matrix_element", [ST("quantum.Rotation", 0, 0, 0)], {}),
    (
        "Rotation.matrix_element",
        [ST("quantum.Rotation", 0, 0, 0), 1, 0, 1, 0],
        {"extra": True},
    ),
]
