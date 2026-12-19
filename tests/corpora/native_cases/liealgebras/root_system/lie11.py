"""Ranked text/list operations over owned Lie children."""

from _native_case_types import ST, T

CASES = [
    (f"{owner}.{method}", [ST(f"liealgebras.{module}.{owner}", T(spec))], {})
    for owner, module, method in (
        ("RootSystem", "root_system", "root_space"),
        ("WeylGroup", "weyl_group", "generators"),
    )
    for spec in ("A1", "A3", "B3", "C3", "D4", "E6", "E7", "E8", "F4", "G2", "E5")
]
