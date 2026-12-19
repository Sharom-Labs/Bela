"""Infinity construction over the existing curve/point field codecs."""

from _native_case_types import RO, T

CASES = []
for modulus in (0, 5, 7, 11):
    curve = RO(
        "sympy.ntheory.elliptic_curve.EllipticCurve",
        a1=0,
        a2=0,
        a3=0,
        a4=1,
        a6=1,
        modulus=modulus,
    )
    CASES.append(("EllipticCurvePoint.point_at_infinity", [curve], {}))
for curve in (None, 1, T("curve")):
    CASES.append(("EllipticCurvePoint.point_at_infinity", [curve], {}))
