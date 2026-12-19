"""Engine-owned polynomial/fraction parent method references."""

from _native_case_types import AD, AM, FG, OB, RG, D, E, T, X

_R = RG("ZZ[x,y]")
_F = FG("QQ", "x", "y")
CASES = [
    ("PolyRing.is_element", [_R, X("ZZ[x,y]", "x+y")], {}),
    ("PolyRing.is_element", [_R, X("QQ[x,y]", "x+y")], {}),
    ("PolyRing.is_element", [_R, 2], {}),
    ("FracField.is_element", [_F, X("QQ(x,y)", "x/y")], {}),
    ("FracField.is_element", [_F, X("ZZ[x,y]", "x+y")], {}),
    ("PolyRing.domain_new", [_R, 2], {}),
    ("PolyRing.domain_new", [RG("QQ[x]"), E("Rational(2,3)")], {}),
    ("PolyRing.domain_new", [_R, 2, D("ZZ")], {}),
    ("FracField.domain_new", [_F, E("Rational(2,3)")], {}),
    ("PolyRing.monomial_basis", [_R, 0], {}),
    ("PolyRing.monomial_basis", [_R, -1], {}),
    ("PolyRing.monomial_basis", [_R, 3], {}),
    ("PolyRing.monomial_basis", [_R, 0.5], {}),
    ("PolyRing.to_domain", [_R], {}),
    ("FracField.to_domain", [_F], {}),
    ("PolyRing.to_field", [_R], {}),
    ("FracField.to_ring", [_F], {}),
    ("PolyRing.ground_new", [_R, 4], {}),
    ("PolyRing.ground_new", [RG("QQ[x]"), E("Rational(2,3)")], {}),
    *[
        ("PolyRing.symmetric_poly", [_R, n], {})
        for n in (0, 1, 2, -1, 3, 0.5, 1.5, 2.5)
    ],
]

CASES += [
    *[
        ("PolyRing.index", [_R, n], {})
        for n in (None, 0, 1, -1, -2, 2, True, T("x"), E("x"))
    ],
    ("PolyRing.index", [_R, X("ZZ[x,y]", "y")], {}),
    ("PolyRing.index", [_R, X("ZZ[x,y]", "x+1")], {}),
    ("PolyRing.index", [_R, E("Integer(1)")], {}),
    ("FracField.index", [_F, X("QQ(x,y)", "y")], {}),
    ("FracField.index", [_F, X("QQ(x,y)", "x/y")], {}),
    ("FracField.index", [_F, X("QQ(x,y)", "x+1")], {}),
    ("FracField.index", [_F, None], {}),
    ("PolyRing.from_list", [_R, [[1, 0], [2]]], {}),
    ("PolyRing.from_list", [RG("QQ[x]"), [E("Rational(2,3)"), 0, 1]], {}),
]

# General source receivers need no frozen parent data.
module = AM(AD("QQ", "x"), 1)
for size, index in [
    (3, 1),
    (3, -3),
    (0, None),
    (-2, 0),
    (2, 2**100),
    (2**100, 0),
    (2**63 - 1, 0),
]:
    receiver = OB(
        "sympy.polys.agca.homomorphisms.ModuleHomomorphism", module, module, ngens=size
    )
    CASES.append(("PolyRing.monomial_basis", [receiver, index], {}))

# Additional PO3 index boundaries share the existing API owner group.
CASES += [
    ("PolyRing.index", [RG("QQ[x,y]"), value], {})
    for value in (None, True, False, 0, 1, -1, -2, 2, -3, 2**100, -2**100,
                  X("QQ[x,y]", "x"), X("QQ[x,y]", "x+y"), "x")
]
CASES += [
    ("FracField.index", [FG("QQ", "x", "y"), value], {})
    for value in (X("QQ(x,y)", "x"), X("QQ(x,y)", "y"),
                  X("QQ(x,y)", "x+y"), X("QQ(x,y)", "1/x"), 0, "x")
]
CASES += [
    ("PolyRing.is_element", [RG("QQ[x,y]"), X("QQ[x,y]", "x")], {}),
    ("PolyRing.is_element", [RG("QQ[x,y]"), 3], {}),
    ("FracField.is_element", [FG("QQ", "x", "y"), X("QQ(x,y)", "x")], {}),
    ("FracField.is_element", [FG("QQ", "x", "y"), 3], {}),
]
