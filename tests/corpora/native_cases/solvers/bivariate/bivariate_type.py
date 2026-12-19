"""Bivariate composites, including the public non-recursive mode."""

from _native_case_types import E, P

CASES = [
    ("bivariate_type", [E("(x+y)**2-3"), E("x"), E("y")], {}),
    ("bivariate_type", [E("x**2*y**2-1"), E("x"), E("y")], {}),
    ("bivariate_type", [E("(x*y+y)**2-1"), E("x"), E("y")], {}),
    ("bivariate_type", [E("x**2+y**3"), E("x"), E("y")], {}),
    ("bivariate_type", [P("(x+y)**2-3"), E("x"), E("y")], {"first": False}),
    ("bivariate_type", [E("sin(x*y)"), E("x"), E("y")], {"first": False}),
    ("bivariate_type", [E("x+y"), E("x"), E("y")], {"first": False}),
    ("bivariate_type", [1, E("x"), E("y")], {"first": False}),
]
