"""Successive-ratio interpolation with exact and floating sequence terms."""

from _native_case_types import E

CASES = [
    ("guess", [values], {})
    for values in [
        [],
        [1],
        [1, 2],
        [0, 1],
        [1, 0, 1],
        [1, 2, 3, 4, 5],
        [1, 4, 9, 16, 25, 36],
        [1, 2, 4, 8, 16],
        [1, 2, 6, 24, 120],
        [0.5, 1.0, 2.0, 4.0, 8.0],
    ]
]
CASES += [
    ("guess", [[1, 2, 6, 24, 120]], {"evaluate": False}),
    ("guess", [[1, 2, 3, 4, 5]], {"all": True}),
    ("guess", [[1, 2, 3, 4, 5]], {"niter": 0}),
    ("guess", [[1, 2, 3, 4, 5]], {"niter": -1}),
    ("guess", [[1, 2, 3, 4, 5]], {"variables": [E("n"), E("m")]}),
    ("guess", [[E("1/2"), E("1/3"), E("1/4"), E("1/5"), E("1/6")]], {}),
    ("guess", [[1, 2, 6, 24, 120]], {"evaluate": False, "all": True}),
]
