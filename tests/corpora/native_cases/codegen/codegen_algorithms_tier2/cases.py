"""Newton ASTs through both adapters, including keywords and failures."""

from _native_case_types import E, T

CASES = [
    ("newtons_method", [E("x**2 - 2"), E("x")], {}),
    ("newtons_method", [E("x**2 - 2"), E("x")], {"itermax": 5}),
    (
        "newtons_method_function",
        [E("x**2 - d_x"), E("x")],
        {"params": [E("x"), E("d_x")]},
    ),
    ("newtons_method_function", [E("x**2 - 2"), E("x")], {}),
    ("newtons_method_function", [E("cos(x) - x**3"), E("x")], {}),
    ("newtons_method_function", [E("x**2 - y"), E("x")], {"params": [E("x"), E("y")]}),
    (
        "newtons_method_function",
        [E("x**2 - 2"), E("x")],
        {"func_name": T("root"), "itermax": 4, "counter": E("i")},
    ),
    (
        "newtons_method_function",
        [E("x**2 - 2"), E("x")],
        {"delta": E("dx"), "atol": E("Rational(1,100)")},
    ),
    (
        "newtons_method_function",
        [E("x**2 - 2"), E("x")],
        {"bounds": [0, 2], "debug": True},
    ),
    ("newtons_method_function", [E("x**2 - 2"), E("x")], {"params": []}),
    ("newtons_method_function", [E("x**2 - y"), E("x")], {}),
    ("newtons_method_function", [E("x**2 - 2"), E("x")], {"unknown_option": 1}),
]
CASES += [
    ("newtons_method", [E("x**2 - 2"), E("x")], {"delta": E("dx"), **options})
    for options in (
        {},
        {"atol": E("Rational(1,1000)"), "rtol": 0},
        {"debug": True},
        {"itermax": 5, "counter": E("i")},
        {"bounds": [0, 2]},
        {"bounds": [0]},
        {"handle_nan": E("Return(x)")},
        {"debug": True, "itermax": 5, "counter": E("i"), "bounds": [0, 2]},
        {"cse": True},
        {"delta_fn": None},
    )
]
