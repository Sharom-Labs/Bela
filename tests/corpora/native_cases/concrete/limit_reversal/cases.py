"""Discrete index lookup and reversal with positional and variable selectors."""

from _native_case_types import E, T

CASES = [
    (f"{ctor}.reverse_order", [E(f"{ctor}(x*y, (x, a, b), (y, 2, 5))"), *indices], {})
    for ctor in ("Sum", "Product")
    for indices in (
        [],
        [0],
        [1],
        [E("x")],
        [E("y")],
        [E("x"), 1],
        [0, 1],
        [-1],
        [100],
        [2**80],
        [True],
        [False],
        [0, 0],
        [E("Integer(0)")],
        [E("z")],
        [T("x")],
    )
]
CASES += [
    ("ExprWithIntLimits.index", [E(f"{ctor}(x*y, (x, a, b), (y, 2, 5))"), variable], {})
    for ctor in ("Sum", "Product")
    for variable in (E("x"), E("y"), E("z"), T("x"), 0, None)
]
CASES += [
    ("ExprWithIntLimits.index", [E("Sum(x, (x, 0, 3), (x, 0, 4))"), E("x")], {}),
]
