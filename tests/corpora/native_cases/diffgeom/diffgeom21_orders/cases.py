"""Reviewed scalar/vector/form order, strict errors and mixed tensor cases."""

from _native_case_types import OB, ST, E, T

from ..diffgeom21_transform.cases import _systems


def _fields():
    """PRIVATE_FUNCTIONS: genuine chart fields and form/tensor constructors."""
    chart = _systems()[0]
    fx = OB("sympy.diffgeom.diffgeom.BaseScalarField", chart, 0)
    fy = OB("sympy.diffgeom.diffgeom.BaseScalarField", chart, 1)
    vx = OB("sympy.diffgeom.diffgeom.BaseVectorField", chart, 0)
    vy = OB("sympy.diffgeom.diffgeom.BaseVectorField", chart, 1)
    dx = OB("sympy.diffgeom.diffgeom.Differential", fx)
    dy = OB("sympy.diffgeom.diffgeom.Differential", fy)
    return fx, fy, vx, vy, dx, dy


fx, fy, vx, vy, dx, dy = _fields()
tp = "sympy.diffgeom.diffgeom.TensorProduct"
wp = "sympy.diffgeom.diffgeom.WedgeProduct"


def _arithmetic(kind, left, right):
    """PRIVATE_FUNCTIONS: ordinary public numeric protocols on real owners."""
    return ST("_obj_slot", left, T(kind), right)


EXPRESSIONS = [
    5,
    None,
    [1, 2],
    E("x"),
    E("sin(x) + x**2"),
    fx,
    vx,
    dx,
    OB(tp, dx, dy),
    OB(tp, vx, vy),
    OB(tp, vx, dx),
    OB(wp, dx, dy),
    OB(tp, OB(tp, dx, dy), dx),
    _arithmetic("add", vx, vy),
    _arithmetic("add", dx, dy),
    _arithmetic("add", fx, dx),
    _arithmetic("add", fx, vx),
    _arithmetic("mul", vx, vy),
    _arithmetic("mul", dx, dy),
    _arithmetic("mul", fx, dx),
    _arithmetic("pow", dx, 2),
    _arithmetic("pow", vx, 2),
]
CASES = [
    (name, [expression], {"_strict": strict})
    for name in ("contravariant_order", "covariant_order")
    for expression in EXPRESSIONS
    for strict in (False, True)
]
