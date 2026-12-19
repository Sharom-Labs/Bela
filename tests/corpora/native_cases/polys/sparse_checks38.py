"""Validation and coefficient protocols on ordinary general sparse owners."""

from _native_case_types import OB, RG, ST, X


def owner(ring, terms):
    return OB("sympy.polys.rings.PolyElement", RG(ring), terms)


CASES = []
for ring, terms in [
    ("ZZ[x]", {(1,): 2, (0,): -1}),
    ("QQ[x]", {(2,): X("QQ", "1/2"), (0,): X("QQ", "-2/3")}),
    ("ZZ[x,y]", {(1, 0): 3}),
    ("QQ[x]", {}),
]:
    CASES.append(("PolyElement._check", [owner(ring, terms)], {}))
for ring, left, right, tolerance in [
    ("ZZ[x]", {(1,): 1, (0,): 1}, {(1,): 1, (0,): 1}, None),
    ("ZZ[x]", {(1,): 1, (0,): 1}, {(1,): 1, (0,): 2}, None),
    ("ZZ[x]", {(1,): 1, (0,): 1}, {(1,): 1}, None),
    ("ZZ[x]", {}, 0, None),
    ("ZZ[x]", {(0,): 2}, 2, None),
    ("QQ[x]", {(1,): X("QQ", "1/2")}, {(1,): X("QQ", "1/2")}, None),
    ("ZZ[x]", {(0,): 1}, X("QQ", "1/2"), None),
]:
    right = owner(ring, right) if isinstance(right, dict) else right
    CASES.append(("PolyElement.almosteq", [owner(ring, left), right, tolerance], {}))

# Existing mathematical C leaves enter the same source constructor; retain
# these as well as actual general owners so composition is tested both ways.
for ring, expression in [("ZZ[x]", "x+1"), ("QQ[x]", "x/2+1/3")]:
    value = X(ring, expression)
    CASES.append(("PolyElement._check", [value], {}))
    CASES.append(("PolyElement.almosteq", [value, value, None], {}))
for ring, left, right, tolerance in [
    ("ZZ[x]", "x+1", "x+2", None),
    ("ZZ[x]", "x+1", "x", None),
    ("ZZ[x]", "0", 0, None),
    ("ZZ[x]", "2", 2, None),
    ("ZZ[x]", "1", X("QQ", "1/2"), None),
    ("RR[x]", "x+1.00001", "x+1", 0.001),
]:
    right = X(ring, right) if isinstance(right, str) else right
    CASES.append(("PolyElement.almosteq", [X(ring, left), right, tolerance], {}))

for name in ("_check", "almosteq"):
    copied = ST("PolyElement.copy", X("QQ[x]", "x/2+1/3"))
    args = [copied] if name == "_check" else [copied, X("QQ[x]", "x/2+1/3")]
    CASES.append(("PolyElement." + name, args, {}))
