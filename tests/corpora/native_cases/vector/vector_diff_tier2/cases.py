"""Derivative maps and rejection of vector/dyadic differentiation variables."""

from _native_case_types import ST, E
from _native_cases_data.vector.vector5.cases import ZERO, D, I, J, X

FIELD = ST("vector.vector.VectorMul", E("x**3"), I)
DYADIC = ST("Vector.outer", FIELD, J)
CASES = [
    ("BasisDependent.diff", [FIELD, E("x")], {}),
    ("BasisDependent.diff", [FIELD, E("x"), 2], {}),
    ("BasisDependent.diff", [FIELD, (E("x"), 2)], {}),
    ("BasisDependent.diff", [FIELD, E("x")], {"evaluate": False}),
    ("BasisDependent.diff", [DYADIC, E("x")], {}),
    ("BasisDependent.diff", [ZERO], {}),
    ("BasisDependent.diff", [ZERO, I], {}),
    ("BasisDependent.diff", [FIELD, I], {}),
    ("BasisDependent.diff", [FIELD, D], {}),
    ("BasisDependent.diff", [FIELD, E("x"), I], {}),
    ("BasisDependent.diff", [ST("vector.vector.VectorMul", X, I), X], {}),
]
