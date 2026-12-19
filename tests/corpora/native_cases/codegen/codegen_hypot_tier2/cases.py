"""Hypot's derivative, including equality versus index-protocol arguments."""

from _native_case_types import ST, E

HYPOT = ST("codegen.cfunctions.hypot", E("x"), E("y"))
CASES = [("hypot.fdiff", [HYPOT], {})]
CASES += [
    ("hypot.fdiff", [HYPOT, i], {})
    for i in (1, 2, True, False, 3, None, 1.0, E("Integer(2)"), E("Float(1)"))
]
