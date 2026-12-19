"""Convolution, transformed sequences and generating-function families."""

from _native_case_types import E, T

# Six terms still determine all six output families for this progression.
# Keep the longer algebraic example below: it exercises a nontrivial square
# root, unlike the ordinary rational/exponential examples.
PROGRESSION = [1, 2, 3, 4, 5, 6]

CASES = [
    ("guess_generating_function", [PROGRESSION], {}),
    (
        "guess_generating_function",
        [PROGRESSION],
        {"types": [T("ogf"), T("lgf"), T("hlgf")]},
    ),
    ("guess_generating_function", [PROGRESSION], {"types": [T("egf")]}),
    (
        "guess_generating_function",
        [[1, 2, 5, 14, 41, 124, 383, 1200, 3799, 12122, 38919]],
        {"types": [T("ogf")]},
    ),
    ("guess_generating_function", [[1] * 4], {"X": E("y"), "types": T("ogf")}),
    ("guess_generating_function", [[0] * 4], {}),
    ("guess_generating_function", [[0, 1, 1, 2, 3, 5]], {"types": [T("ogf")]}),
    (
        "guess_generating_function",
        [[1, 1, 2, 6, 24]],
        {"types": [T("ogf"), T("egf"), T("lgf")]},
    ),
    (
        "guess_generating_function",
        [[1, 1, 2, 6, 24]],
        {"types": [T("lgdegf")]},
    ),
    ("guess_generating_function", [[1] * 8], {"types": []}),
    ("guess_generating_function", [[]], {}),
    ("guess_generating_function", [[1] * 8], {"types": [T("ogf")], "maxsqrtn": 0}),
    ("guess_generating_function", [[1] * 8], {"types": [T("ogf")], "maxsqrtn": 0.5}),
    ("guess_generating_function", [[1] * 8], {"types": [T("ogf")], "maxsqrtn": 1.5}),
    ("guess_generating_function", [[1] * 8], {"types": [T("ogf")], "maxsqrtn": None}),
    ("guess_generating_function", [[1] * 8], {"types": None}),
]
