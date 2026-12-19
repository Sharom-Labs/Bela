"""Real covariant operators with flat/polar Christoffel arrays and field calls."""

from _native_case_types import OB, ST, C, E

from ..diffgeom21_metric.cases import polar
from ..diffgeom21_orders.cases import _arithmetic, _fields
from ..diffgeom21_transform.cases import _systems

fx, fy, vx, vy, dx, dy = _fields()
zeros = [[[0, 0], [0, 0]], [[0, 0], [0, 0]]]
polar_christoffel = ST("metric_to_Christoffel_2nd", polar)
CASES = [
    (
        "BaseCovarDerivativeOp.__new__",
        [C("diffgeom.diffgeom.BaseCovarDerivativeOp"), _systems()[0], index, array],
        {},
    )
    for index, array in (
        (0, zeros),
        (1, zeros),
        (0, polar_christoffel),
        (1, polar_christoffel),
        (-1, zeros),
        (E("i"), zeros),
        (0, [[1], [2, 3]]),
        (0, None),
        (0, 3),
    )
]
CASES += [
    (
        "BaseCovarDerivativeOp.__call__",
        [
            OB(
                "sympy.diffgeom.diffgeom.BaseCovarDerivativeOp",
                _systems()[0],
                index,
                array,
            ),
            field,
        ],
        {},
    )
    for index, array in (
        (0, zeros),
        (1, zeros),
        (0, polar_christoffel),
        (1, polar_christoffel),
    )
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
