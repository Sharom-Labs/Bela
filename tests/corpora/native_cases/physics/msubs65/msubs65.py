"""Derivative barriers, simultaneous maps, smart fractions, private source helpers."""

from _native_case_types import E, M

CASES = [
    ("msubs", [E("x + y"), {E("x"): 2}, {E("y"): 3}], {}),
    ("msubs", [E("x + y"), {E("x"): E("y"), E("y"): E("x")}], {}),
    ("msubs", [E("x + y"), {E("x"): 1}, {E("x"): 4}], {"unused": True}),
    ("msubs", [E("Derivative(f(x), x) + f(x)"), {E("f(x)"): 2}], {}),
    ("msubs", [E("sin(x)/tan(x)"), {E("x"): 0}], {"smart": True}),
    ("msubs", [E("(x**2-1)/(x-1)"), {E("x"): 1}], {"smart": True}),
    ("msubs", [E("x")], {}),
    ("msubs", [M("((x, y),)"), {E("x"): 3}], {}),
    ("_sub_func", [E("x+y"), {E("x+y"): 7}], {}),
    ("_sub_func", [E("x+y"), {}], {}),
    ("_sub_func", [E("Derivative(f(x), x)"), {E("f(x)"): 2}], {}),
    ("_tan_repl_func", [E("tan(x)")], {}),
    ("_tan_repl_func", [E("x")], {}),
    ("_tan_repl_func", [E("x+y")], {}),
    ("_fraction_decomp", [E("x/y**2")], {}),
    ("_fraction_decomp", [E("x*y")], {}),
    ("_fraction_decomp", [E("x+y")], {}),
    ("_smart_subs", [E("sin(x)/tan(x)"), {E("x"): 0}], {}),
    ("_smart_subs", [E("x/y"), {E("x"): 6, E("y"): 3}], {}),
    ("msubs", [E("x/y"), {E("x"): 6, E("y"): 3}], {"smart": True}),
    ("msubs", [], {}),
]
