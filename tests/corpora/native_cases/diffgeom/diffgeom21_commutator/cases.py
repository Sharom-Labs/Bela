"""Commutator validation, simplification and real mixed-chart owners."""

from _native_case_types import OB, C, E

from ..diffgeom21_orders.cases import _arithmetic, _fields
from ..diffgeom21_transform.cases import _systems

fx, fy, vx, vy, dx, dy = _fields()
other = OB("sympy.diffgeom.diffgeom.BaseVectorField", _systems()[1], 0)
commutator = OB("sympy.diffgeom.diffgeom.Commutator", vx, other)
CASES = [
    ("Commutator.__new__", [C("diffgeom.diffgeom.Commutator"), left, right], {})
    for left, right in (
        (vx, vy),
        (vx, vx),
        (vx, _arithmetic("mul", fx, vy)),
        (_arithmetic("mul", fx, vx), _arithmetic("mul", fy, vy)),
        (vx, other),
        (E("x"), vx),
        (dx, vx),
        (vx, 3),
        (None, vy),
    )
]
CASES += [
    ("Commutator.__call__", [commutator, field], {})
    for field in (fx, fy, _arithmetic("mul", fx, fy), E("z"), 3)
]
