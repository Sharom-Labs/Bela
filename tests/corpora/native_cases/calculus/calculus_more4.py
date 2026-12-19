"""Finite differentiation through derivative and stencil kernels."""

from _native_case_types import E

CASES = [
    ("monotonicity_helper", [E("x**2"), E("Lambda(t,t>=0)"), E("Interval(0,oo)")], {}),
    ("monotonicity_helper", [E("x**2"), E("Lambda(t,t>=0)")], {}),
    ("monotonicity_helper", [E("5"), E("Lambda(t,t>=0)")], {}),
    ("differentiate_finite", [E("sin(x)"), E("x")], {}),
    ("differentiate_finite", [E("sin(x)"), E("x"), 2], {}),
    (
        "differentiate_finite",
        [E("f(x)*g(x)"), E("x")],
        {"points": [E("x-h"), E("x+h")]},
    ),
    ("differentiate_finite", [E("f(x)*Derivative(g(x),x)"), E("x")], {}),
    ("differentiate_finite", [E("sin(x)"), E("x")], {"evaluate": True}),
]
