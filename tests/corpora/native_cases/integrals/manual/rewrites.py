"""Exact empty-match behavior and real Wild-symbol rewrite results."""

from _native_case_types import ST, E, T

# A genuine Wild from an existing public constructor, accessed by the generic
# item protocol: no expression-parser extension or per-class fixture codec.
WILD = ST("_obj_slot", ST("heaviside_pattern", E("x")), T("getitem"), 3)
CASES = [
    ("rewrites_rule", [(E(f), symbol)], {})
    for f in ["1/cos(x)", "sec(x)", "cos(x)", "sin(x)", "2/cos(x)", "1", "1/cos(2*x)"]
    for symbol in [E("x"), WILD]
]
CASES += [
    ("rewrites_rule", [value], {})
    for value in [
        None,
        1,
        [],
        [1],
        [1, 2, 3],
        [None, None],
        [1, None],
        [T("raw"), None],
    ]
]
CASES += [("rewrites_rule", [], {}), ("rewrites_rule", [None, None], {})]
