"""Component evalf precision, substitutions, dyadics and empty maps."""

from _native_case_types import ST, E, T
from _native_cases_data.vector.vector5.cases import ZERO, I, J, V

FIELD = ST("vector.vector.VectorMul", E("Rational(1,3)"), I)
SYMBOLIC = ST("vector.vector.VectorMul", E("sin(x)"), I)
DYADIC = ST("Vector.outer", FIELD, J)
CASES = [
    ("BasisDependent.evalf", [V], {}),
    ("BasisDependent.evalf", [FIELD], {}),
    ("BasisDependent.evalf", [FIELD, 30], {}),
    ("BasisDependent.evalf", [FIELD, None], {}),
    ("BasisDependent.evalf", [DYADIC, 20], {}),
    ("BasisDependent.evalf", [SYMBOLIC, 20], {"subs": {E("x"): 1}}),
    ("BasisDependent.evalf", [FIELD, 10], {"chop": True}),
    ("BasisDependent.evalf", [ZERO], {}),
    ("BasisDependent.evalf", [ZERO, T("bad")], {"maxn": T("bad")}),
]
