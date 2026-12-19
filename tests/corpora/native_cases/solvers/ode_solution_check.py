"""Scalar, collection and system ODE solution checks."""

from _native_case_types import E

CASES = [
    ("checkodesol", [E("Derivative(f(x),x)"), E("Eq(f(x),C1)")], {}),
    ("checkodesol", [E("Derivative(f(x),x,2)"), E("x**2")], {}),
    ("checkodesol", [E("Derivative(f(x),x)-f(x)"), E("Eq(f(x),exp(x))")], {}),
    ("checkodesol", [E("Derivative(f(x),x)"), [E("Eq(f(x),C1)"), E("x")]], {}),
    ("checkodesol", [E("Derivative(f(x),x)"), (E("Eq(f(x),C1)"), E("x"))], {}),
    ("checkodesol", [E("Derivative(f(x),x)"), E("Eq(f(x)**2,x)")], {}),
    ("checkodesol", [[E("Derivative(f(x),x)")], [E("Eq(f(x),C1)")]], {}),
    ("checkodesol", [E("Derivative(f(x),x)"), E("C1")], {"func": E("x")}),
    ("checkodesol", [E("Derivative(f(x),x)"), E("C1")], {"order": 1}),
    (
        "checkodesol",
        [E("Derivative(f(x),x)"), E("Eq(f(x)**2,x)")],
        {"solve_for_func": False},
    ),
]
