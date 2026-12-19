"""Genuine tensor/wedge construction, factor extraction and nested tensors."""

from _native_case_types import OB, C, E

from ..diffgeom21_orders.cases import _fields

fx, fy, vx, vy, dx, dy = _fields()
CASES = [
    ("DiffgeomTensorProduct.__new__", [C(f"diffgeom.diffgeom.{name}"), *args], {})
    for name in ("TensorProduct", "WedgeProduct")
    for args in (
        [],
        [2],
        [E("x"), E("y")],
        [dx],
        [vx],
        [2, dx],
        [dx, dy],
        [vx, vy],
        [vx, dx],
        [2, fx, dx, dy],
        [OB("sympy.diffgeom.diffgeom.TensorProduct", dx, dy), dx],
    )
]
