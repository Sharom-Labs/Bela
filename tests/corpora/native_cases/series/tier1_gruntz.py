"""Gruntz transport: portable SubsSet results and rewriting in both adapters."""

from _native_case_types import OB, E

CASES = [
    ("mrv", [E("5"), E("x")], {}),
    ("mrv", [E("sin(3)"), E("x")], {}),
    ("mrv", [E("x"), E("x + 1")], {}),
    # Successful nonempty-set workflows run in native_tier1_gruntz.c.
    ("rewrite", [E("x"), OB("sympy.series.gruntz.SubsSet"), E("x"), E("w")], {}),
    ("rewrite", [E("x"), {}, E("x"), E("w")], {}),
]
