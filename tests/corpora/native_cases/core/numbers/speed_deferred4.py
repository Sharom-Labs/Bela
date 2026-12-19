"""Shared operations restored after relaxing strict speed non-regression."""

from _native_case_types import C, E, T

CASES = [
    ("ilcm", [4, 6, 10], {}),
    ("ilcm", [0, 4], {}),
    ("igcd_lehmer", [100, 45], {}),
    ("igcd_lehmer", [-12, 0], {}),
    ("igcdex", [100, 2004], {}),
    ("igcdex", [0, 0], {}),
    ("integer_nthroot", [16, 2], {}),
    ("integer_nthroot", [17, 2], {}),
    ("integer_nthroot", [16, 10**20], {}),
    ("integer_nthroot", [-1, 2], {}),
    ("integer_log", [1024, 2], {}),
    ("integer_log", [-125, 5], {}),
    ("isqrt", [1023], {}),
    ("isqrt", [3.9], {}),
    ("num_digits", [1000], {}),
    ("num_digits", [True], {}),
    ("num_digits", [0, 2], {}),
    ("num_digits", [-100, 2], {}),
    ("trailing", [1024], {}),
    ("trailing", [12.5], {}),
    ("trailing", [T("8")], {}),
    ("mod_inverse", [3, 11], {}),
    ("mod_inverse", [-3, 11], {}),
    ("mod_inverse", [E("2/7"), E("5/2")], {}),
    ("mod_inverse", [2, 4], {}),
]
CASES += [
    (op, [x], {})
    for op in ["fuzzy_bool", "fuzzy_not"]
    for x in [None, True, False, 0, 1, 2, E("true"), E("false"), E("x")]
]
CASES += [
    (op, [x], {})
    for op in ["fuzzy_and", "fuzzy_or", "fuzzy_xor", "fuzzy_nand"]
    for x in [
        [],
        [True],
        [False, None],
        [True, None],
        [True, False],
        [None, False],
        [1, 0],
        [E("true"), E("false")],
    ]
]
CASES += [
    (cls + ".class_key", [C(cls)], {})
    for cls in ["Add", "Atom", "Basic", "Mul", "Number", "Pow"]
]
CASES += [
    (cls + ".to_anf", [E(expr)], {"deep": deep})
    for cls, expr in [
        ("And", "And(x,Or(y,z))"),
        ("Or", "Or(x,y)"),
        ("Not", "Not(x)"),
        ("Equivalent", "Equivalent(x,y)"),
        ("Implies", "Implies(x,y)"),
    ]
    for deep in [True, False]
]
CASES += [("Atom.doit", [E("x")], {"deep": False})]
CASES += [
    ("BooleanAtom." + method, [E(value), 1], {"unused": True})
    for method in ["simplify", "expand"]
    for value in ["true", "false"]
]
CASES += [("prod", [x], {}) for x in [[], [1, 2, 3], [E("x"), E("x+1"), 2]]]
CASES += [("prod", [[], 5], {})]
CASES += [
    ("Add.extract_leading_order", [E(expr), E("x")], {})
    for expr in ["x+1+1/x**5", "1+x", "x+x**2"]
]
CASES += [("Add.extract_leading_order", [E("x+y+x*y"), [E("x"), E("y")]], {})]
CASES += [("Expr.as_ordered_factors", [E(expr)], {}) for expr in ["x", "x+y"]]
CASES += [("trailing", [x], {}) for x in [None, T(""), False]]
