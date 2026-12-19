"""Actual function-valued Wigner symbols, not the distinct cg coefficient."""

from _native_case_types import ST, E

CASES = []
for values in [
    (1, 1, 0, 0, 0, 0),
    (2, 2, 2, 0, 0, 0),
    (0, 0, 0, 0, 0, 0),
    (E("x"), 1, 0, 0, 0, 0),
    (E("1/2"), E("1/2"), 0, E("1/2"), E("-1/2"), 0),
    (E("1/3"), 1, 0, 0, 0, 0),
]:
    receiver = ST("quantum.physics.wigner.Wigner3j", *values)
    CASES.append(("Wigner3jFn.doit", [receiver], {}))
    CASES.append(("Wigner3jFn.doit", [receiver], {"deep": False}))
