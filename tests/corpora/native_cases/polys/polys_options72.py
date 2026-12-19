"""Options cloning on the dictionary protocol, without coercing updates."""

from _native_case_types import OB, D, E

CASES = []
for original, updates in (
    ({}, {}),
    ({1: 2}, {}),
    ({1: 2}, {1: 3, 4: 5}),
    ({1: [2]}, {3: [4]}),
):
    CASES.append(("Options.clone", [original, updates], {}))
CASES.append(("Options.clone", [{1: 2}], {}))
for updates in (None, 3, []):
    CASES.append(("Options.clone", [{}, updates], {}))
for original in (None, 3, []):
    CASES.append(("Options.clone", [original], {}))
for pairs in ("((1,2),(3,4))", "((1,2,3),)", "((1,),)"):
    owner = OB("sympy.polys.agca.ideals.Ideal", D("ZZ"), items=E(f"Lambda((),{pairs})"))
    CASES.append(("Options.clone", [{}, owner], {}))
