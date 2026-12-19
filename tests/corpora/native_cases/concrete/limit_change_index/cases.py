"""Linear discrete-index substitutions and their source failures."""

from _native_case_types import E

SUM = E("Sum(x, (x,a,b))")
PRODUCT = E("Product(x*y, (x,1,2), (y,1,3))")
CASES = [
    ("ExprWithIntLimits.change_index", [SUM, E("x"), E(trafo)], kwargs)
    for trafo in ("x+1", "-x", "x+u", "-x-u", "u*x+v", "2*x", "x**2", "1", "sin(x)")
    for kwargs in ({}, {"newvar": E("y")})
]
CASES += [
    ("ExprWithIntLimits.change_index", [PRODUCT, E("x"), E("x+3"), E("k")], {}),
    ("ExprWithIntLimits.change_index", [PRODUCT, E("y"), E("-y"), E("l")], {}),
    ("ExprWithIntLimits.change_index", [SUM, E("z"), E("z+1")], {}),
    ("ExprWithIntLimits.change_index", [SUM, E("x"), 1], {}),
    (
        "ExprWithIntLimits.change_index",
        [E("Sum(x,(x,1,2),(x,1,3))"), E("x"), E("x+1")],
        {},
    ),
]
