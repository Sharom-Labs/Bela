"""Antisymmetric and partial contractions in real field/permutation order."""

from _native_case_types import OB

from ..diffgeom21_orders.cases import _arithmetic, _fields

fx, fy, vx, vy, dx, dy = _fields()
CASES = [
    (
        "WedgeProduct.__call__",
        [OB("sympy.diffgeom.diffgeom.WedgeProduct", *factors), *fields],
        {},
    )
    for factors in ((dx, dy), (vx, vy), (dx, _arithmetic("mul", fx, dy)))
    for fields in (
        [],
        [None],
        [vx],
        [vx, vy],
        [vy, vx],
        [vx, vx],
        [fx, fy],
        [None, vy],
        [vx, None],
        [vx, vy, vx],
    )
]
