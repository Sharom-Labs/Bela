"""Forward component evaluation hints for vectors, dyadics and typed zeros."""

from _native_case_types import ST, E
from _native_cases_data.vector.vector5.cases import ZERO, I, J, V

INTEGRAL = ST("vector.vector.VectorMul", E("Integral(x, (x, 0, 1))"), I)
DERIVATIVE = ST(
    "vector.vector.VectorMul", E("Derivative(sin(x), x, evaluate=False)"), J
)
SUM = ST("vector.vector.VectorMul", E("Sum(x, (x, 1, 3))"), I)
CASES = [
    ("BasisDependent.doit", [V], {}),
    ("BasisDependent.doit", [INTEGRAL], {}),
    ("BasisDependent.doit", [INTEGRAL], {"deep": False}),
    ("BasisDependent.doit", [DERIVATIVE], {}),
    ("BasisDependent.doit", [SUM], {}),
    ("BasisDependent.doit", [ST("Vector.outer", INTEGRAL, J)], {}),
    ("BasisDependent.doit", [ZERO], {}),
    ("BasisDependent.doit", [ST("Vector.outer", ZERO, J)], {}),
    ("BasisDependent.doit", [ZERO], {"arbitrary": None, "deep": False}),
]
