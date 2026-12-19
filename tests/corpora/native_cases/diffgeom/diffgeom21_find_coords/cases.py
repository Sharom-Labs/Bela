"""Coordinate discovery reads real field aliases, not printed symbol names."""

from _native_case_types import OB, E

from ..diffgeom21_orders.cases import _arithmetic, _fields
from ..diffgeom21_transform.cases import _systems

fx, fy, vx, vy, dx, dy = _fields()
other = OB("sympy.diffgeom.diffgeom.BaseVectorField", _systems()[1], 0)
CASES = [
    ("_find_coords", [value], {})
    for value in (
        fx,
        vx,
        dx,
        _arithmetic("add", fx, fy),
        _arithmetic("add", vx, other),
        E("x+1"),
        3,
        None,
    )
]
