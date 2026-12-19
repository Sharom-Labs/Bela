"""Ordinary field-based conversion delegation (no extension-specific codec)."""

from _native_case_types import OB, D

IDEAL = "sympy.polys.agca.ideals.Ideal"
CASES = []
for destination in ("ZZ", "QQ", "EX"):
    for value in (0, 3, -5):
        CASES.append(
            (
                "Domain.from_MonogenicFiniteExtension",
                [D(destination), OB(IDEAL, D("ZZ"), rep=value), OB(IDEAL, D("ZZ"))],
                {},
            )
        )
