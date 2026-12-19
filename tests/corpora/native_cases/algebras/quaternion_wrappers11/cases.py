"""Uncovered Quaternion scalar/vector operations on general Basic-backed nodes."""

from _native_case_types import ST, E, K, T

KEY = T("sympy.algebras.quaternion.Quaternion")
CASES = []
for parts in [
    (1, 2, 3, 4),
    (0, 0, 0, 0),
    (E("x"), 0, 0, 0),
    (0, E("sin(x)"), E("cos(x)"), 0),
]:
    q = ST("_obj_construct", KEY, *parts)
    for method in [
        "scalar_part",
        "vector_part",
        "norm",
        "is_pure",
        "is_zero_quaternion",
        "angle",
        "mensor",
        "to_Matrix",
    ]:
        CASES.append(("Quaternion." + method, [q], {}))
    CASES.append(("Quaternion.to_Matrix", [q], {"vector_only": True}))
for elements in [[], [1], [1, 2], [1, 2, 3], [1, 2, 3, 4], [1, 2, 3, 4, 5]]:
    CASES.append(("Quaternion.from_Matrix", [K("Quaternion"), elements], {}))
