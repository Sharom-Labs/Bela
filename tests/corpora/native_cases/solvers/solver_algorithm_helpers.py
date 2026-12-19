"""Riccati, factored polynomial systems and exact linear programming."""

from _native_case_types import ST, E, P


def poly(expr):
    return ST("polys.polytools.Poly", E(expr), E("x"))


CASES = [
    ("riccati_normal", [E("w"), E("x"), E("1/x"), E("x")], {}),
    ("riccati_inverse_normal", [E("y"), E("x"), E("1/x"), E("x")], {}),
    ("riccati_inverse_normal", [E("y"), E("x"), 0, 1, 0], {}),
    ("val_at_inf", [P("x**2+1"), P("x**4+1"), E("x")], {}),
    ("val_at_inf", [poly("0"), P("x"), E("x")], {}),
    ("inverse_transform_poly", [P("x+1"), P("x**2+2"), E("x")], {}),
    ("limit_at_inf", [P("x**2+1"), P("x**3+2"), E("x")], {}),
    ("limit_at_inf", [P("2*x+1"), P("x+2"), E("x")], {}),
    ("construct_c_case_1", [poly("1"), P("x**2"), E("x"), 0], {}),
    ("construct_c_case_2", [poly("1"), P("x**4"), E("x"), 0, 4], {}),
    ("construct_c", [poly("1"), P("x**4"), E("x"), [0], [4]], {}),
    ("construct_c", [poly("1"), P("x**2"), E("x"), [0], [2]], {}),
    ("construct_c", [poly("1"), P("x"), E("x"), [0], [1]], {}),
    ("construct_d_case_4", [{4: 1, 3: 0, 2: 0, 1: 0}, 2], {}),
    ("construct_d_case_5", [{0: 1, -1: 0}], {}),
    ("construct_d_case_6", [poly("1"), P("x**2"), E("x")], {}),
    ("construct_d", [P("x**4"), poly("1"), E("x"), -4], {}),
    ("construct_d", [poly("1"), poly("1"), E("x"), 0], {}),
    ("construct_d", [poly("1"), P("x**2"), E("x"), 2], {}),
    ("rational_laurent_series", [poly("1"), P("x**2"), E("x"), 0, 2, 2], {}),
    ("rational_laurent_series", [poly("1"), P("x**2"), E("x"), 0, 2, -1], {}),
    ("rational_laurent_series", [poly("1"), P("x**2"), E("x"), 0, 2, 0], {}),
    ("rational_laurent_series", [P("x**2+1"), P("x**2-1"), E("x"), E("oo"), 0, 3], {}),
    ("solve_riccati", [E("f(x)"), E("x"), 0, 0, 1], {}),
    ("solve_riccati", [E("f(x)"), E("x"), 0, 0, 1], {"gensol": True}),
    ("solve_riccati", [E("f(x)"), E("x"), E("0"), E("0"), E("1")], {}),
    ("solve_riccati", [E("f(x)"), E("x"), E("0"), E("0"), E("1")], {"gensol": True}),
    ("factor_system", [[E("x**2-1"), E("y-1")]], {}),
    ("factor_system", [[E("a*x"), E("y")], [E("x"), E("y")]], {}),
    ("factor_system_cond", [[E("a*x"), E("y")], [E("x"), E("y")]], {}),
    ("factor_system_bool", [[E("a*x"), E("y")], [E("x"), E("y")]], {}),
    ("factor_system_poly", [[P("x**2-1"), P("x-1")]], {}),
    ("factor_system_poly", [[E("x**2-1")]], {}),
    ("solve_poly_system", [[E("x**2-1"), E("y-x")], E("x"), E("y")], {}),
    ("solve_poly_system", [[E("x-1"), E("x-2")], E("x")], {}),
    ("solve_poly_system", [[1]], {}),
    ("solve_triangulated", [[E("x**2-1"), E("y-x")], E("x"), E("y")], {}),
]
