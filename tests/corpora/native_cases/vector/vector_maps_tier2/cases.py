"""Scalar maps retain vector and dyadic structure, including empty maps."""

from _native_case_types import ST, E, T
from _native_cases_data.vector.vector5.cases import ZERO, I, J

TRIG = ST("vector.vector.VectorMul", E("sin(x)**2+cos(x)**2"), I)
POLY = ST("vector.vector.VectorMul", E("x**2-1"), J)
DYADIC = ST("Vector.outer", ST("vector.vector.VectorMul", E("x**2-1"), I), J)
CASES = [
    (f"BasisDependent.{op}", [v], {})
    for op in ("simplify", "trigsimp", "factor")
    for v in (ZERO, I, TRIG, POLY, DYADIC)
]
CASES += [
    ("BasisDependent.factor", [POLY, E("x")], {}),
    ("BasisDependent.factor", [POLY], {"not_an_option": True}),
    ("BasisDependent.factor", [ZERO], {"not_an_option": True}),
    ("BasisDependent.trigsimp", [TRIG], {"method": T("fu")}),
    ("BasisDependent.simplify", [TRIG], {"ratio": 1.0}),
]
