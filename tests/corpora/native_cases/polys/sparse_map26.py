"""Callback mapping drops zero entries and rows, but retains insertion order."""

from _native_case_types import FH, E

CASES = [
    ("unop_dict", [data, function], {})
    for data, function in [
        ({}, FH("sin(x)")),
        ({0: {}}, FH("sin(x)")),
        ({0: {0: 0, 2: 1}, 3: {1: 0}}, FH("sin(x)")),
        ({3: {2: E("x"), 1: 0}, 0: {1: E("pi")}}, FH("sin(x)")),
        ({0: {0: 0, 1: E("pi")}}, FH("cos(x)")),
    ]
]
