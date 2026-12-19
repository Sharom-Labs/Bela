"""Lie derivatives of scalar, vector and tensor fields plus invalid directions."""

from _native_case_types import OB, C, E

from ..diffgeom21_orders.cases import _arithmetic, _fields
from ..diffgeom21_transform.cases import _systems

fx, fy, vx, vy, dx, dy = _fields()
tensor = OB("sympy.diffgeom.diffgeom.TensorProduct", dx, dy)
other = OB("sympy.diffgeom.diffgeom.BaseVectorField", _systems()[1], 0)
CASES = [
    ("LieDerivative.__new__", [C("diffgeom.diffgeom.LieDerivative"), v, expr], {})
    for v, expr in (
        (vx, fx),
        (vx, fy),
        (_arithmetic("add", vx, vy), fx),
        (vx, vy),
        (vx, other),
        (vx, tensor),
        (vx, dx),
        (fx, dx),
        (dx, fx),
        (3, fx),
        (vx, 3),
        (vx, E("x")),
    )
]
owner = OB("sympy.diffgeom.diffgeom.LieDerivative", vx, tensor)
CASES += [
    ("LieDerivative.__call__", [owner, *args], {})
    for args in ([vx, vy], [vy, vx], [], [vx], [vx, vy, vx])
]
