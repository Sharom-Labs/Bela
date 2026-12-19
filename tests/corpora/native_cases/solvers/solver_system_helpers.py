"""Matrix, ODE-system and integer-equation solver entry points."""

from _native_case_types import E, M, T

CASES = [
    ("det_perm", [M("((x,1),(2,y))")], {}),
    ("det_minor", [M("((x,1),(2,y))")], {}),
    ("det_quick", [M("((x,1),(2,y))")], {}),
    ("det_quick", [M("((1,2),(3,4))")], {}),
    ("det_quick", [M("((1,2),(3,4))")], {"method": E("berkowitz")}),
    ("det_quick", [M("((1,2),(3,4))")], {"method": T("berkowitz")}),
    ("inv_quick", [M("((x,1),(0,y))")], {}),
    ("inv_quick", [M("((1,2),(3,4))")], {}),
    ("solve_linear_system", [M("((1,2,3),(2,1,3))"), E("x"), E("y")], {}),
    ("minsolve_linear_system", [M("((1,2,3),(2,1,3))"), E("x"), E("y")], {}),
    (
        "minsolve_linear_system",
        [M("((1,2,3),(2,1,3))"), E("x"), E("y")],
        {"quick": True},
    ),
    ("solve_linear_system_LU", [M("((1,2,3),(2,1,3))"), [E("x"), E("y")]], {}),
    ("solve_undetermined_coeffs", [E("a*x+b-2*x-3"), [E("a"), E("b")], E("x")], {}),
    (
        "solve_undetermined_coeffs",
        [E("a*x+b-2*x-3"), [E("a"), E("b")], [E("x")]],
        {"dict": True},
    ),
    ("matrix_exp", [M("((1,1),(0,1))"), E("t")], {}),
    ("matrix_exp_jordan_form", [M("((1,1),(0,1))"), E("t")], {}),
    ("linodesolve_type", [M("((1,1),(0,1))"), E("t")], {}),
    ("linodesolve", [M("((1,1),(0,1))"), E("t")], {}),
    (
        "linodesolve",
        [M("((1,0),(0,1))"), E("t")],
        {"b": M("((1,),(0,))"), "doit": True},
    ),
    ("linodesolve", [[[1]], E("t")], {}),
    (
        "linear_ode_to_matrix",
        [[E("Derivative(f(t),t)-f(t)")], [E("f(t)")], E("t"), 1],
        {},
    ),
    (
        "linear_ode_to_matrix",
        [[E("Derivative(f(t),t)-f(t)**2")], [E("f(t)")], E("t"), 1],
        {},
    ),
    (
        "linear_ode_to_matrix",
        [[E("Derivative(f(t),t,2)-f(t)")], [E("f(t)")], E("t"), 1],
        {},
    ),
    ("canonical_odes", [[E("Derivative(f(t),t)-f(t)")], [E("f(t)")], E("t")], {}),
    ("dsolve_system", [[E("Derivative(f(t),t)-f(t)")]], {}),
    ("dsolve_system", [[E("Derivative(f(t),t)-f(t)")]], {"ics": {E("f(0)"): 2}}),
    ("diophantine", [E("x+y-1")], {}),
    ("diophantine", [E("x**2-y**2")], {}),
    ("diophantine", [E("x+y-1")], {"syms": {E("x"), E("y")}}),
    ("diophantine", [E("x+y-1")], {"syms": [E("y"), E("x")]}),
    ("diop_solve", [E("2*x+3*y-5")], {}),
    ("diop_solve", [E("x**2+y**2-5")], {}),
]
