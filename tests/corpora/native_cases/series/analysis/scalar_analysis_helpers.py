"""Asymptotic wrappers and scalar sum factoring."""

from _native_case_types import E

CASES = [
    ("factor_sum", [E("Sum(x*y,(x,1,3))")], {}),
    ("factor_sum", [E("x*y"), [(E("x"), 1, 3)]], {}),
    ("factor_sum", [E("Sum(-x*y-x,(x,1,3))")], {"sign": False}),
    ("factor_sum", [[E("2*x+2*y"), E("x*z+y*z")]], {}),
    ("aseries", [E("exp(-x)"), E("x")], {}),
    ("aseries", [E("1/x"), E("x")], {}),
    ("aseries", [E("sin(1/x)"), E("x"), 4], {}),
    ("aseries", [E("exp(-x)")], {}),
]
