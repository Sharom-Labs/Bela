"""Finite integer, truth-value and numerical helper shapes."""

from _native_case_types import E

CASES = [
    ("igcd", *([12, 18], {})),
    ("comp", *([E("Float('2.0')"), E("2")], {})),
    ("evalf_integer", *([E("1234"), 20, {}], {})),
    ("evalf_rational", *([E("2/3"), 20, {}], {})),
    ("evalf_float", *([E("Float('2.0')"), 20, {}], {})),
]

CASES += [
    ("evalf_integer", [E("Integer(15)"), 2, {}], {}),
    ("evalf_rational", [E("Rational(15,16)"), 2, {}], {}),
]
