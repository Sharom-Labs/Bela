"""Old-ring constructor dispatch, ground conversion and intrinsic errors."""

from _native_case_types import AD, OF, C, D, E

R = AD("ZZ", "x", order="lex")
Q = AD("QQ", "x", order="lex")
F = OF("ZZ", "x")
CASES = [
    ("PolynomialRingBase.new", [R, [1, 0, -2]], {}),
    ("PolynomialRingBase.new", [Q, [1, 2]], {}),
    ("PolynomialRingBase.new", [R, 3], {}),
    ("PolynomialRingBase._ground_new", [R, 3], {}),
    ("GlobalPolynomialRing.new", [R, [1, 0, -2]], {}),
    ("GlobalPolynomialRing.new", [R, {(2,): 1, (0,): -2}], {}),
    ("GlobalPolynomialRing.new", [R, 3], {}),
    ("GlobalPolynomialRing.new", [Q, E("1/2")], {}),
    ("PolynomialRingBase.factorial", [R, 3], {}),
    ("PolynomialRingBase.factorial", [Q, 3], {}),
    ("PolynomialRingBase.poly_ring", [R, E("y")], {}),
    ("PolynomialRingBase.frac_field", [R, E("y")], {}),
    ("OldFractionField.new", [F, ([1, 0], [1, 1])], {}),
    ("OldFractionField.new", [F, [1, 0]], {}),
    ("OldFractionField.factorial", [F, 3], {}),
    ("OldFractionField.poly_ring", [F, E("y")], {}),
    ("OldFractionField.frac_field", [F, E("y")], {}),
]

CASES.extend(
    [
        # TODO(new-op): ('DMP.__new__', [...], {}),
    ]
)


CASES.extend(
    [
        ("DMP.__new__", [C("DMP"), [1, 2], D("QQ")], {}),
        ("DMP.__new__", [C("DMP"), [1, 2], D("QQ"), 0], {}),
        ("DMP.__new__", [C("DMP"), 3, D("ZZ"), 0], {}),
    ]
)
