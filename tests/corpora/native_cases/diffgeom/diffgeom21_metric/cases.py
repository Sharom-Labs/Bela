"""Real fields, nonsymmetric forms, singular metrics and curved arrays."""

from _native_case_types import OB, ST, E

from ..diffgeom21_orders.cases import _arithmetic, _fields
from ..diffgeom21_transform.cases import _systems

fx, fy, vx, vy, dx, dy = _fields()
xx = OB("sympy.diffgeom.diffgeom.TensorProduct", dx, dx)
yy = OB("sympy.diffgeom.diffgeom.TensorProduct", dy, dy)
xy = OB("sympy.diffgeom.diffgeom.TensorProduct", dx, dy)
flat = _arithmetic("add", xx, yy)
variable = _arithmetic("add", _arithmetic("mul", fx, xx), yy)
polar = _arithmetic("add", xx, _arithmetic("mul", _arithmetic("pow", fx, 2), yy))
exponential = ST("Basic.subs", E("exp(2*z)"), E("z"), fx)
curved = _arithmetic(
    "add",
    _arithmetic("mul", exponential, xx),
    _arithmetic("mul", _arithmetic("pow", fx, 2), yy),
)
nonsymmetric = _arithmetic("add", flat, xy)
other_form = OB(
    "sympy.diffgeom.diffgeom.Differential",
    OB("sympy.diffgeom.diffgeom.BaseScalarField", _systems()[1], 0),
)
mixed = _arithmetic(
    "add", xx, OB("sympy.diffgeom.diffgeom.TensorProduct", other_form, other_form)
)
wedge = OB("sympy.diffgeom.diffgeom.WedgeProduct", dx, dy)
OPS = (
    "twoform_to_matrix",
    "metric_to_Christoffel_1st",
    "metric_to_Christoffel_2nd",
    "metric_to_Riemann_components",
    "metric_to_Ricci_components",
)
CASES = [
    (op, [expr], {})
    for op in OPS
    for expr in (
        flat,
        variable,
        polar,
        curved,
        nonsymmetric,
        xx,
        mixed,
        wedge,
        E("x"),
        3,
        None,
    )
]
