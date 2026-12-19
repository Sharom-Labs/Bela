"""Directional covariant derivatives preserve constructor and call semantics."""

from _native_case_types import OB, C, E

from ..diffgeom21_base_covar.cases import polar_christoffel, zeros
from ..diffgeom21_orders.cases import _arithmetic, _fields
from ..diffgeom21_transform.cases import _systems

fx, fy, vx, vy, dx, dy = _fields()
other = OB("sympy.diffgeom.diffgeom.BaseVectorField", _systems()[1], 0)
weighted = _arithmetic("add", _arithmetic("mul", fx, vx), _arithmetic("mul", fy, vy))
CASES = [
    (
        "CovarDerivativeOp.__new__",
        [C("diffgeom.diffgeom.CovarDerivativeOp"), v, array],
        {},
    )
    for v, array in (
        (vx, zeros),
        (weighted, zeros),
        (vx, polar_christoffel),
        (fx, zeros),
        (dx, zeros),
        (3, zeros),
        (None, zeros),
        (_arithmetic("add", vx, other), zeros),
        (vx, None),
    )
]
CASES += [
    (
        "CovarDerivativeOp.__call__",
        [OB("sympy.diffgeom.diffgeom.CovarDerivativeOp", v, array), field],
        {},
    )
    for v, array in ((vx, zeros), (weighted, zeros), (weighted, polar_christoffel))
    for field in (
        fx,
        fy,
        _arithmetic("mul", fx, vx),
        _arithmetic("mul", fy, vy),
        dx,
        E("x"),
        3,
    )
]
