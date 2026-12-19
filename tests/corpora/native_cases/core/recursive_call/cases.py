"""Recursive application of callable symbolic nodes."""

from _native_case_types import OB, E

from ...diffgeom.diffgeom21_orders.cases import _arithmetic, _fields
from ...diffgeom.diffgeom21_transform.cases import _systems

CASES = [
    ("Basic.rcall", [E(expression), *args], {})
    for expression, args in (
        ("x", []),
        ("x", [E("z")]),
        ("Integer(2)", []),
        ("x + y", [E("z")]),
        ("sin(x) + y", [E("z")]),
        ("Lambda(x, x + 1)", [2]),
        ("x + Lambda(y, 2*y)", [E("z")]),
        ("Tuple(Lambda(x, x + 1), y)", [2]),
        ("Lambda((x, y), x + y)", [2, 3]),
        ("Lambda(x, x + 1)", []),
        ("Lambda(x, x + 1)", [2, 3]),
    )
]

# Keep the historical prefix above, then the geometry owner's controls.
fx, fy, vx, vy, dx, dy = _fields()
point = OB("sympy.diffgeom.diffgeom.Point", _systems()[0], [2, 3])
CASES += [
    ("Basic.rcall", [E("x"), E("z")], {}),
    ("Basic.rcall", [E("x**2 + 1"), E("z")], {}),
    ("Basic.rcall", [E("Lambda(y, 2*y)"), E("z")], {}),
    ("Basic.rcall", [E("x + Lambda(y, 2*y)"), E("z")], {}),
    ("Basic.rcall", [fx, point], {}),
    ("Basic.rcall", [_arithmetic("add", fx, fy), point], {}),
    ("Basic.rcall", [vx, fx], {}),
    ("Basic.rcall", [_arithmetic("add", vx, vy), _arithmetic("mul", fx, fy)], {}),
    ("Basic.rcall", [dx, vx], {}),
    ("Basic.rcall", [E("Integer(3)"), point], {}),
]
