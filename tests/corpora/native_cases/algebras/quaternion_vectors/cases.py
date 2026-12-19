"""Pure-vector quaternion geometry and symbolic uncertainty."""

from _native_case_types import ST, E, T

Q = "sympy.algebras.quaternion.Quaternion"


def quaternion(parts):
    return ST("_obj_construct", T(Q), *parts)


CASES = [
    (operation, [quaternion(left), quaternion(right)], {})
    for operation in ["Quaternion.parallel", "Quaternion.orthogonal"]
    for left, right in [
        ((0, 1, 0, 0), (0, 2, 0, 0)),
        ((0, 1, 0, 0), (0, 0, 1, 0)),
        ((0, 0, 0, 0), (0, 2, 3, 4)),
        ((1, 1, 0, 0), (0, 1, 0, 0)),
        ((0, 1, 0, 0), (1, 1, 0, 0)),
        ((E("a"), E("x"), 1, 0), (0, 1, 0, 0)),
        ((0, E("x"), 1, 0), (0, 1, E("x"), 0)),
    ]
]
CASES += [
    (
        "Quaternion.vector_coplanar",
        [quaternion(first), quaternion(second), quaternion(third)],
        {},
    )
    for first, second, third in [
        ((0, 1, 0, 0), (0, 0, 1, 0), (0, 0, 0, 1)),
        ((0, 1, 0, 0), (0, 0, 1, 0), (0, 1, 1, 0)),
        ((0, 0, 0, 0), (0, 0, 1, 0), (0, 0, 0, 1)),
        ((1, 1, 0, 0), (0, 0, 1, 0), (0, 0, 0, 1)),
        ((0, 1, 0, 0), (0, 1, 0, 0), (1, 0, 1, 0)),
        ((E("a"), E("x"), 0, 0), (0, 0, 1, 0), (0, 0, 0, 1)),
    ]
]
