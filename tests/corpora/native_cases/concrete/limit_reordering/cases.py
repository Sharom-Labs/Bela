"""Discrete limit reorderings and source argument/error semantics."""

from _native_case_types import E

SUM = E("Sum(x*y*z, (x,1,2), (y,1,3), (z,1,4))")
PRODUCT = E("Product(x*y, (x,1,2), (y,1,3))")
CASES = [
    ("ExprWithIntLimits.reorder", [SUM], {}),
    ("ExprWithIntLimits.reorder", [SUM, (E("x"), E("y"))], {}),
    ("ExprWithIntLimits.reorder", [SUM, (E("x"), E("y")), (E("x"), E("z"))], {}),
    ("ExprWithIntLimits.reorder", [SUM, (E("y"), 0)], {}),
    ("ExprWithIntLimits.reorder", [SUM, (True, False)], {}),
    ("ExprWithIntLimits.reorder", [PRODUCT, (0, 1)], {}),
    ("ExprWithIntLimits.reorder", [SUM, (0,)], {}),
    ("ExprWithIntLimits.reorder", [SUM, (0, 1, 2)], {}),
    ("ExprWithIntLimits.reorder", [SUM, (E("0"), 1)], {}),
    ("ExprWithIntLimits.reorder", [SUM, (E("a"), E("y"))], {}),
    ("ExprWithIntLimits.reorder", [E("Sum(x, (x,1,2),(x,1,3))"), (E("x"), 1)], {}),
]
CASES += [
    ("ExprWithIntLimits.reorder_limit", [SUM, x, y], {})
    for x, y in [
        (0, 2),
        (0, 0),
        (True, False),
        (-1, 0),
        (0, -1),
        (3, 0),
        (E("0"), E("2")),
    ]
]
CASES += [
    ("ExprWithIntLimits.reorder_limit", [PRODUCT, 0, 1], {}),
    ("ExprWithIntLimits.reorder_limit", [E("Sum(x*y,(x,1,y),(y,1,3))"), 0, 1], {}),
]
