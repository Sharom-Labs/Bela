"""Full and partial tensor contractions through genuine field owners."""

from _native_case_types import OB

from ..diffgeom21_orders.cases import _arithmetic, _fields

fx, fy, vx, vy, dx, dy = _fields()
CASES = [
    (
        "DiffgeomTensorProduct.__call__",
        [OB("sympy.diffgeom.diffgeom.TensorProduct", *factors), *fields],
        {},
    )
    for factors in ((dx, dy), (vx, vy), (vx, dx), (dx, _arithmetic("mul", fx, dy)))
    for fields in (
        [],
        [None],
        [vx],
        [vx, vy],
        [vy, vx],
        [fx, fy],
        [None, vy],
        [vx, None],
        [vx, vy, vx],
    )
]
