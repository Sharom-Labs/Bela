"""Directional derivatives use real fields and preserve raw argument errors."""

from _native_case_types import OB, E

from ..diffgeom21_orders.cases import _arithmetic, _fields
from ..diffgeom21_transform.cases import _systems

fx, fy, vx, vy, dx, dy = _fields()
point = OB("sympy.diffgeom.diffgeom.Point", _systems()[0], [1, 2])
CASES = [
    ("BaseVectorField.__call__", [vector, argument], {})
    for vector in (vx, vy)
    for argument in (
        None,
        3,
        True,
        E("3"),
        E("x + 1"),
        fx,
        fy,
        _arithmetic("add", fx, fy),
        _arithmetic("pow", fx, 2),
        vx,
        dx,
        point,
    )
]
