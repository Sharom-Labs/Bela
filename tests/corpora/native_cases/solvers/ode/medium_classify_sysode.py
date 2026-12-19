"""ODE classification: function inference, equations, coefficients and failures."""

from _native_case_types import E

SYSTEMS = [
    [E("Derivative(f(x),x) - g(x)"), E("Derivative(g(x),x) + f(x)")],
    [E("Eq(Derivative(f(x),x),f(x)+g(x))"), E("Eq(Derivative(g(x),x),g(x))")],
    [E("Derivative(f(x),x) - x*f(x)"), E("Derivative(g(x),x) - g(x)")],
    [E("Derivative(f(x),x,2) + f(x)"), E("Derivative(g(x),x,2) + g(x)")],
    [E("Derivative(f(x),x) - f(x)*g(x)"), E("Derivative(g(x),x) + f(x)*g(x)")],
]
CASES = [
    ("classify_sysode", [equations], {"funcs": funcs})
    for equations in SYSTEMS
    for funcs in [None, [E("f(x)"), E("g(x)")]]
]
CASES += [
    ("classify_sysode", [equations], {})
    for equations in [[], [E("Derivative(f(x),x)")], [E("f(x)"), E("g(x)")]]
]
CASES += [("classify_sysode", [SYSTEMS[0]], {"funcs": [E("f(x)")]})]
CASES += [("classify_sysode", [SYSTEMS[0]], {"ignored_option": True})]
CASES += [
    (
        "classify_sysode",
        [[E("Derivative(f(x),x) + Derivative(g(x),x)"), E("f(x)-g(x)")]],
        {},
    )
]
