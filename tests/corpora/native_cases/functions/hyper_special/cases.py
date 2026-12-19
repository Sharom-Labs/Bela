"""Gauss, Kummer, zero and unevaluated hypergeometric fallback."""

from _native_case_types import E

CASES = [
    ("hyperexpand_special", [ap, bq, E(z)], {})
    for ap, bq, z in [
        ([1, 1], [3], "1"),
        ([E("a"), E("b")], [E("c")], "1"),
        ([E("1"), E("2")], [E("2")], "-1"),
        ([E("2"), E("1")], [E("2")], "-1"),
        ([E("1"), E("-2")], [E("-2")], "-1"),
        ([1], [], "0"),
        ([1, 2], [3], "z"),
        ([], [], "z"),
        ([1], [2], "exp_polar(2*pi*I)"),
        ([1, 2], [3], "exp_polar(2*pi*I)"),
    ]
]
