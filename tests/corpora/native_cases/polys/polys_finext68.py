"""General-owner finite-extension protocols (valid unbound source calls)."""

from _native_case_types import OB, D

CASES = [
    (
        "MonogenicFiniteExtension.characteristic",
        [OB("sympy.polys.agca.ideals.Ideal", D("ZZ"), domain=D(domain))],
        {},
    )
    for domain in ("ZZ", "QQ", "GF(2)", "GF(7)")
]
CASES += [
    ("MonogenicFiniteExtension.is_negative", [owner, value], {})
    for owner in (None, 3, D("QQ"))
    for value in (None, -1, [1, 2], "uninspected")
]
