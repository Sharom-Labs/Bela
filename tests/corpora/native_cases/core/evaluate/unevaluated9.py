"""Unevaluated wrapper: exact retained fields, star arguments and evaluate."""

from _native_case_types import OB, C, E

KEY = "sympy.simplify.cse_main.Unevaluated"
CASES = [
    (name, [OB(KEY, C("sin"), [E("x"), E("y")])], {})
    for name in ["Unevaluated.__str__", "Unevaluated.__repr__"]
]
CASES += [
    ("Unevaluated.as_unevaluated_basic", [OB(KEY, C(func), args)], {})
    for func, args in [
        ("sin", [0]),
        ("cos", [0]),
        ("exp", [0]),
        ("Add", [E("x"), E("x")]),
        ("Mul", [E("x"), E("x")]),
        ("sin", None),
        ("sin", 1),
        ("sin", False),
        ("sin", [1, 2]),
    ]
]
