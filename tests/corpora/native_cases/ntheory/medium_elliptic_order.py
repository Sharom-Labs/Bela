"""Curve/point constructor-field records, over QQ and finite fields."""

from _native_case_types import RO, E


def point(a4, a6, x, y, z=1, modulus=0, a1=0, a2=0, a3=0):
    curve = RO(
        "sympy.ntheory.elliptic_curve.EllipticCurve",
        a4=a4,
        a6=a6,
        a1=a1,
        a2=a2,
        a3=a3,
        modulus=modulus,
    )
    return RO(
        "sympy.ntheory.elliptic_curve.EllipticCurvePoint", x=x, y=y, z=z, curve=curve
    )


CASES = [
    ("EllipticCurvePoint.order", [p], {})
    for p in [
        point(-1, 0, 0, 0),
        point(-1, 0, 1, 0),
        point(-1, 0, -1, 0),
        point(-1, 0, 0, 1, 0),
        point(0, 1, 0, 1),
        point(0, 1, 0, -1),
        point(0, 1, 2, 3),
        point(0, 1, 2, -3),
        point(0, 1, -1, 0),
        point(-1, 1, 0, 1),
        point(-1, 1, 0, -1),
        point(E("Rational(1,4)"), E("-Rational(1,4)"), 1, 1),
        point(1, 1, 0, 1, modulus=5),
        point(1, 1, 0, 4, modulus=5),
        point(1, 1, 2, 1, modulus=5),
        point(1, 1, 3, 4, modulus=5),
        point(1, 1, 4, 2, modulus=5),
        point(1, 1, 0, 1, 0, modulus=5),
        point(-1, 0, 0, 0, a1=1, a3=1),
    ]
]
