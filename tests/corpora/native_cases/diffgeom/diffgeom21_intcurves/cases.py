"""Integral curves: actual fields/Points, coefficient shapes and source errors."""

from _native_case_types import OB, E

from ..diffgeom21_orders.cases import _arithmetic, _fields
from ..diffgeom21_transform.cases import _systems

fx, fy, vx, vy, dx, dy = _fields()
chart, other = _systems()
point = OB("sympy.diffgeom.diffgeom.Point", chart, [2, 3])
rotation = _arithmetic(
    "add",
    _arithmetic("mul", _arithmetic("mul", -1, fy), vx),
    _arithmetic("mul", fx, vy),
)
CASES = []
for vector in (vx, rotation):
    for order in (-1, 0, 1, 3):
        for coefficients in (False, True):
            CASES.append(
                (
                    "intcurve_series",
                    [vector, E("t"), point],
                    {"n": order, "coeffs": coefficients},
                )
            )
    for system in (None, other):
        CASES.append(("intcurve_diffequ", [vector, E("t"), point, system], {}))
        CASES.append(
            ("intcurve_series", [vector, E("t"), point], {"coord_sys": system, "n": 3})
        )
for vector in (None, 1, E("z"), dx):
    CASES.append(("intcurve_series", [vector, E("t"), point], {"n": None}))
    CASES.append(("intcurve_diffequ", [vector, E("t"), point], {}))
for order in (None, 2.5, E("n"), True):
    CASES.append(("intcurve_series", [vx, E("t"), point], {"n": order}))
for name in ("intcurve_series", "intcurve_diffequ"):
    CASES.append((name, [vx, E("t"), None], {}))
