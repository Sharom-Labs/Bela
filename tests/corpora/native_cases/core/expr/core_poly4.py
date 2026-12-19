"""Core expression/equality polynomial conversion methods."""

from _native_case_types import E

CASES = [
    ("Expr.as_poly", [E("x**2+x*y")], {}),
    ("Expr.as_poly", [E("x**2+sin(y)"), E("x"), E("y")], {}),
    ("Expr.as_poly", [E("(x+1)**2"), E("x")], {}),
    ("Expr.as_poly", [E("2")], {}),
    ("Equality.as_poly", [E("Eq(x**2,1,evaluate=False)"), E("x")], {}),
    ("Equality.as_poly", [E("Eq(sin(x),x,evaluate=False)"), E("x")], {}),
]
