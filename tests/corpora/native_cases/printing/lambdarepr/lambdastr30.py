"""Lambda source composition from real symbolic/primitive arguments."""

from _native_case_types import E, T

CASES = [
    ("lambdastr", [E("x"), E("x**2")], {}),
    ("lambdastr", [(E("x"), E("y")), [E("x+y"), (E("y"),)]], {}),
    ("lambdastr", [(E("x"), (E("y"), E("z"))), E("x+y+z")], {}),
    ("lambdastr", [[], []], {}),
    ("lambdastr", [(E("f(x)"),), E("f(x)+1")], {}),
    ("lambdastr", [(E("x"), E("y")), E("x+y")], {"dummify": True}),
    ("lambdastr", [T("x,y"), T("x+y")], {}),
    ("lambdastr", [{T("x"): 1, T("y"): 2}, E("x+y")], {}),
    ("_recursive_to_string", [E("Lambda(x,x)"), E("x")], {}),
    ("_recursive_to_string", [E("Lambda(x,x)"), [E("x")]], {}),
]
