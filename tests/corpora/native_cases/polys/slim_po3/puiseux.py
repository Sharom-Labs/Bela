"""Puiseux slot kernels retain the binding slots' operand and error policy."""

from _native_case_types import UP, UR, X

CASES = []
for domain in ("ZZ", "QQ", "GF(7)"):
    ring = UR(domain, "x")
    x = UP(ring, {(1,): 1})
    f = UP(ring, {(2,): 1, (0,): 2})
    for name in ("add", "sub", "mul", "truediv"):
        for other in (0, 1, -2, x, f):
            CASES.append((f"PuiseuxPoly.__{name}__", [f, other], {}))
        for other in (0, 1, -2):
            CASES.append((f"PuiseuxPoly.__r{name}__", [x, other], {}))
    for exponent in (-2, 0, 1, 3, X("QQ", "1/2")):
        CASES.append(("PuiseuxPoly.__pow__", [x, exponent], {}))
    for other in (x, f, 0, 1):
        CASES.append(("PuiseuxPoly.__eq__", [x, other], {}))
    for p in (x, f, UP(ring, {})):
        CASES.append(("PuiseuxPoly.__str__", [p], {}))
