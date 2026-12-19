"""Shared ODE classification and retained problem-state cases."""

from _native_case_types import ST, E, T

PROBLEM = ST(
    "_obj_construct",
    T("sympy.solvers.ode.single.SingleODEProblem"),
    E("f(x).diff(x)-f(x)"),
    E("f(x)"),
    E("x"),
)

CASES = [
    ("classify_ode", [E("Eq(f(x).diff(x), 0)"), E("f(x)")], {}),
    ("classify_ode", [E("f(x).diff(x, 2) + 3*f(x).diff(x) + 2*f(x) - 4")], {}),
    ("classify_ode", [E("f(x).diff(x) + f(x)"), E("f(x)")], {"prep": False}),
    ("classify_ode", [E("f(x).diff(x)-1"), E("f(x)")], {}),
    ("classify_ode", [E("f(x).diff(x)"), E("f(x,x)")], {}),
    ("SingleODEProblem.__init__", [PROBLEM, E("f(x).diff(x)"), E("f(x)"), E("x")], {}),
    ("SingleODEProblem.__init__", [PROBLEM, 0, E("f(x)"), E("x")], {}),
    ("SingleODEProblem._get_eq_preprocessed", [PROBLEM], {}),
    ("SingleODEProblem.get_numbered_constants", [PROBLEM], {}),
    ("SingleODEProblem.get_numbered_constants", [PROBLEM, 3], {}),
    ("SingleODEProblem.get_numbered_constants", [PROBLEM, -3], {}),
    ("SingleODEProblem.get_numbered_constants", [PROBLEM, 2, -2, "D"], {}),
    ("SingleODEProblem.get_numbered_constants", [PROBLEM, 1.5], {}),
    ("SingleODEProblem.iter_numbered_constants", [E("x")], {}),
    (
        "SingleODEProblem.get_linear_coefficients",
        [PROBLEM, E("f(x).diff(x)-f(x)"), E("f(x)"), 1],
        {},
    ),
    (
        "SingleODEProblem.get_linear_coefficients",
        [PROBLEM, E("f(x).diff(x)+sin(f(x))"), E("f(x)"), 1],
        {},
    ),
    (
        "SingleODEProblem.get_linear_coefficients",
        [PROBLEM, E("x+1"), E("f(x)"), -1],
        {},
    ),
]
